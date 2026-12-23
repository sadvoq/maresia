//! As páginas da pessoa: favoritos, busca, recentes, o que está ligado, perfis e atalhos.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use pengvin_mod::input::PAD_B;

use crate::atalhos::{self, Bind, CHORDS, Press, RESCUE, clash, name, refused, warning};
use crate::busca::{HEAD, Typing, fits, search};
use crate::catalogo::{self, key};
use crate::menu::{Choice, Command, Item, Keys, Kind, Level, Menu, Nav, Own, Page, VISIBLE, Value};
use crate::meu::Preset;

/// Quanto tempo a segunda vez vale como "tenho certeza"; o mesmo do mapa, em `engine.rs`.
const SURE: Duration = Duration::from_secs(8);
/// Sem apertar nada, a espera de um atalho desiste: o controle nunca fica preso.
const WAIT: Duration = Duration::from_secs(15);
const AGAIN: &str = "Aperte de novo para confirmar: não tem volta";
const NOTICE: f32 = 3.2;
const LOOSE: usize = 300;

/// Se X e Y do controle são do menu. No Windows, sem como esconder os dois do jogo, não são.
pub static XY: AtomicBool = AtomicBool::new(true);

pub fn xy() -> bool {
    XY.load(Ordering::Relaxed)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Buzz {
    Tap,
    Refuse,
}

#[derive(Clone, PartialEq)]
enum Target {
    /// Chave da linha, e o atalho que será trocado.
    Row(String, Option<Bind>),
    OpenPad,
    OpenKey,
}

/// Esperando a pessoa apertar o botão ou a tecla de um atalho.
pub(crate) struct Capture {
    target: Target,
    label: &'static str,
    since: Instant,
    id: u32,
    held: u32,
}

/// O que o X faz na linha escolhida.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Extra {
    Search,
    Erase,
    Raise,
    Forget,
    Off,
    Normal,
    Save,
    Unbind,
}

impl Extra {
    const fn label(self) -> &'static str {
        match self {
            Self::Search => "Buscar",
            Self::Erase => "Apagar",
            Self::Raise => "Subir",
            Self::Forget => "Tirar",
            Self::Off => "Desligar",
            Self::Normal => "Normal",
            Self::Save => "Gravar",
            Self::Unbind => "Apagar",
        }
    }
}

const fn note(label: &'static str, help: &'static str) -> Item {
    Item { label, help, kind: Kind::Own(Own::Text) }
}

impl Command {
    /// O que não dá para desfazer pede para apertar duas vezes. Revelar o mapa já pergunta sozinho.
    pub const fn no_way_back(self) -> bool {
        matches!(self, Self::Story(_)) || matches!(self, Self::Cash(n) if n < 0)
    }
}

impl Page {
    /// Páginas montadas com o que é da pessoa; o destaque delas não é lembrado.
    pub const fn is_personal(self) -> bool {
        matches!(
            self,
            Self::Favorites | Self::Search | Self::Recent | Self::Active | Self::Shortcuts | Self::Pick | Self::Capture
        )
    }
}

/// Próxima parada numa lista longa: uma tela, ou o começo de uma letra perto disso se ela estiver
/// em ordem.
pub(crate) fn leap(items: &[Item], at: usize, right: bool) -> usize {
    let last = items.len().saturating_sub(1);
    let to = if right { (at + VISIBLE).min(last) } else { at.saturating_sub(VISIBLE) };
    let letter = |i: usize| items[i].label.chars().next();
    if items.len() <= VISIBLE * 3 || !items.is_sorted_by_key(|i| i.label) {
        return to;
    }
    // Volta até o começo da letra, sem parar onde já estava.
    let start = (0..=to).rev().take_while(|&i| letter(i) == letter(to)).last().unwrap_or(to);
    if right && start <= at { to } else { start }
}

impl Menu {
    fn page(&self) -> Page {
        self.levels.last().map_or(Page::Root, |l| l.page)
    }

    fn chosen(&self) -> Option<Item> {
        self.items.get(self.levels.last()?.selected).copied()
    }

    /// Com o menu aberto fica embaixo; fechado, vira aviso na tela.
    fn tell(&mut self, text: String) {
        if self.open {
            self.say(text);
        } else {
            self.notify(text, NOTICE);
        }
    }

    fn refuse(&mut self, text: &str) {
        self.buzz = Some(Buzz::Refuse);
        self.tell(text.to_owned());
    }

    // ---- páginas ----

    pub(crate) fn page_items(&self, page: Page) -> Vec<Item> {
        let known = |keys: &[String]| -> Vec<Item> { keys.iter().filter_map(|k| Some(self.find(k)?.0)).collect() };
        let mut items = match page {
            Page::Favorites => {
                let mine = known(&self.mine.favorites);
                if mine.is_empty() {
                    vec![note("Nenhum favorito ainda", "Aperte Y em qualquer linha do menu, até carro e lugar. No teclado, Home.")]
                } else {
                    mine
                }
            }
            Page::Recent => {
                let mine = known(&self.mine.recent);
                if mine.is_empty() {
                    return vec![note("Nada usado ainda", "Carros, armas, lugares e ações aparecem aqui.")];
                }
                mine
            }
            Page::Active => {
                let mut on = page.items();
                on.extend(catalogo::all().entries.iter().map(|e| e.item).filter(|i| self.is_live(i)));
                if on.len() == 1 {
                    return vec![note("Nada ligado", "Tudo está como o jogo faz.")];
                }
                return on;
            }
            Page::Search => {
                let mut rows = vec![Item { label: "", help: "", kind: Kind::Own(Own::Field) }];
                rows.extend((0..HEAD - 1).map(|i| Item {
                    label: "",
                    help: "A escreve, X apaga. Desça para os resultados. No teclado, é só digitar.",
                    kind: Kind::Own(Own::Keys(i as u8)),
                }));
                rows.extend(search(&self.typing.text).iter().map(|e| e.item));
                rows.extend(self.loose.iter().filter(|l| fits(&self.typing.text, l.1.label)).map(|l| l.1));
                if rows.len() == HEAD && !self.typing.text.is_empty() {
                    rows.push(note("Nada encontrado", "Tente menos letras. Vale em português e em inglês."));
                }
                return rows;
            }
            Page::Shortcuts => {
                let mut rows: Vec<Item> = (0..self.mine.binds.len())
                    .map(|i| Item {
                        label: self.label_of(&self.mine.binds[i].key),
                        help: "Vale com o menu fechado. A troca o botão, X apaga.",
                        kind: Kind::Own(Own::Bind(i)),
                    })
                    .collect();
                rows.extend(page.items());
                return rows;
            }
            Page::Pick => {
                let mut keys = self.mine.favorites.clone();
                keys.extend(self.mine.recent.iter().filter(|k| !self.mine.favorites.contains(k)).cloned());
                let rows = known(&keys);
                if rows.is_empty() {
                    return vec![note("Marque um favorito antes", "Ou segure Y em qualquer linha do menu. No teclado, End.")];
                }
                return rows;
            }
            Page::Capture => {
                let label = self.capture.as_ref().map_or("", |c| c.label);
                return vec![
                    Item { label, help: "Aperte junto e solte. B cancela; no teclado, Backspace.", kind: Kind::Own(Own::Held) },
                ];
            }
            Page::Presets => {
                let mut rows = page.items();
                for (row, _) in rows.iter_mut().zip(self.mine.own).filter(|r| r.1) {
                    row.help = "Gravado por você. X grava de novo o que está ligado agora.";
                }
                return rows;
            }
            Page::Spots => self.spot_rows(false),
            Page::Race => self.track_rows(false),
            Page::ForgetTracks if !self.tracks.is_empty() => return self.track_rows(true),
            Page::MyScenes => self.moment_rows(false),
            Page::ForgetScenes if !self.moments.is_empty() => return self.moment_rows(true),
            Page::DriveTo => self.drive_rows(),
            Page::ForgetSpots if !self.spots.is_empty() => return self.spot_rows(true),
            _ => return page.items(),
        };
        items.extend(page.items());
        items
    }

    /// A linha de uma chave: do catálogo, ou das que o motor montou nesta sessão.
    pub(crate) fn find(&self, key: &str) -> Option<(Item, &'static str)> {
        let fixed = catalogo::all().find(key).map(|e| (e.item, e.home));
        fixed.or_else(|| self.loose.iter().find(|l| l.0 == key).map(|l| (l.1, l.2)))
    }

    fn label_of(&self, key: &str) -> &'static str {
        self.find(key).map_or("Opção que não existe mais", |e| e.0.label)
    }

    /// À direita de uma ação: o atalho dela ou, nas páginas da pessoa, de que categoria veio.
    pub(crate) fn run_note(&self, n: usize) -> Value {
        let Some((_, bind)) = self.marks.get(n) else { return Value::None };
        if let Some(b) = bind {
            return Value::Note(b);
        }
        if !matches!(self.page(), Page::Favorites | Page::Search | Page::Recent | Page::Pick) {
            return Value::None;
        }
        let home = self.items.get(n).and_then(key).and_then(|k| self.find(&k)).map_or("", |e| e.1);
        Value::Note(self.lang().text(home))
    }

    fn is_live(&self, item: &Item) -> bool {
        match item.kind {
            Kind::Toggle(t) => self.on(t) && !t.is_taste(),
            Kind::Choice(c) => self.pick(c) != 0 && !c.is_taste(),
            _ => false,
        }
    }

    pub(crate) fn live(&self) -> usize {
        let now = Preset::now(&self.toggles, &self.choices);
        now.toggles.iter().filter(|&&on| on).count() + now.choices.iter().filter(|&&c| c != 0).count()
    }

    /// Favorito e atalho de cada linha, para o desenho não procurar a cada quadro.
    pub(crate) fn mark(&mut self) {
        let lang = self.lang();
        let home = self.levels.first().and_then(|l| Page::Root.items().get(l.selected).map(|i| i.label)).unwrap_or("");
        for item in &self.items {
            // Montadas pelo motor (o carro e a arma de agora): ficam conhecidas até o jogo fechar.
            let Some(key) = key(item).filter(|k| self.find(k).is_none()) else { continue };
            if self.loose.len() >= LOOSE {
                self.loose.remove(0);
            }
            self.loose.push((key, *item, home));
        }
        self.marks = self
            .items
            .iter()
            .map(|i| {
                let Some(key) = key(i) else { return (false, None) };
                let bind = self.mine.binds.iter().find(|b| b.key == key);
                (self.mine.favorites.contains(&key), bind.map(|b| name(b.press, lang)))
            })
            .collect();
    }

    /// Guarda em que linha cada página aberta estava.
    pub(crate) fn keep(&mut self) {
        for l in self.levels.iter().skip(1).filter(|l| !l.page.is_personal()) {
            self.seen.retain(|s| s.0 != l.page);
            self.seen.push((l.page, l.selected, l.top));
        }
    }

    pub(crate) fn enter(&mut self, page: Page) {
        self.keep();
        if page == Page::Search {
            self.typing = Typing::default();
        }
        let start = if page == Page::Search { Typing::start() } else { 0 };
        let (selected, top) = self.seen.iter().find(|s| s.0 == page).map_or((start, 0), |s| (s.1, s.2));
        self.levels.push(Level { page, selected, top });
        self.reload();
    }

    /// A lista pode ter encolhido: o destaque nunca fica fora dela.
    pub(crate) fn fit(&mut self) {
        let count = self.items.len();
        let Some(l) = self.levels.last_mut() else { return };
        l.selected = l.selected.min(count.saturating_sub(1));
        l.top = l.top.min(count.saturating_sub(VISIBLE));
        if l.selected < l.top {
            l.top = l.selected;
        } else if l.selected >= l.top + VISIBLE {
            l.top = l.selected + 1 - VISIBLE;
        }
    }

    // ---- escolher uma linha ----

    /// `far`: veio de um atalho, com o menu fechado.
    pub(crate) fn act(&mut self, item: Item, far: bool) {
        let lang = self.lang();
        match item.kind {
            Kind::Link(page) => {
                if far {
                    self.keep();
                    self.levels.truncate(1);
                    let home = key(&item).and_then(|k| self.find(&k)).map_or("", |e| e.1);
                    if let Some(i) = Page::Root.items().iter().position(|i| i.label == home) {
                        self.levels[0].selected = i;
                    }
                    self.open = true;
                }
                self.enter(page);
            }
            Kind::Toggle(t) => {
                self.toggles[t as usize] ^= true;
                if far {
                    let state = lang.text(if self.on(t) { "ligado" } else { "desligado" });
                    self.tell(format!("{}: {state}", lang.text(item.label)));
                }
            }
            Kind::Choice(c) => {
                self.choices[c as usize] = (self.pick(c) + 1) % c.labels().len();
                self.season.touched(c);
                if far {
                    self.tell(format!("{}: {}", lang.text(item.label), lang.text(c.labels()[self.pick(c)])));
                }
            }
            Kind::Run(c) => {
                let Some(key) = key(&item) else { return };
                if c.no_way_back() && !self.sure_of(&key) {
                    return;
                }
                self.push(c);
                if !matches!(c, Command::AllOff | Command::ForgetSpot(..)) {
                    self.mine.used(key);
                }
            }
            Kind::Own(o) => self.own(o),
        }
    }

    /// Pede confirmação na primeira vez; na segunda, responde que sim.
    fn sure_of(&mut self, key: &str) -> bool {
        if self.sure.take().is_some_and(|(k, at)| k == key && at.elapsed() < SURE) {
            return true;
        }
        self.sure = Some((key.to_owned(), Instant::now()));
        self.refuse(AGAIN);
        false
    }

    fn own(&mut self, own: Own) {
        match own {
            Own::Text | Own::Field | Own::Held => {}
            Own::Keys(line) => {
                if self.typing.press(usize::from(line)) {
                    self.reload();
                }
            }
            Own::ClearRecent => {
                self.mine.recent.clear();
                self.mine.touch();
                self.reload();
            }
            Own::Preset(i) => {
                let Some(p) = self.mine.presets[i] else {
                    return self.refuse("Perfil vazio: ligue o que quiser e aperte X aqui para gravar");
                };
                let was = Preset::now(&self.toggles, &self.choices) == p;
                self.all_off();
                if !was {
                    for t in crate::menu::Toggle::ALL.iter().filter(|t| p.toggles[**t as usize]) {
                        self.toggles[*t as usize] = true;
                    }
                    for c in Choice::ALL.iter().filter(|c| p.choices[**c as usize] != 0) {
                        self.choices[*c as usize] = p.choices[*c as usize];
                    }
                }
                self.tell(if was { "Tudo desligado" } else { "Perfil ligado" }.into());
            }
            Own::NewBind => self.enter(Page::Pick),
            Own::Bind(i) => {
                if let Some(b) = self.mine.binds.get(i).cloned() {
                    self.ask(Target::Row(b.key.clone(), Some(b)));
                }
            }
            Own::OpenPad => self.ask(Target::OpenPad),
            Own::OpenKey => self.ask(Target::OpenKey),
            Own::OpenReset => {
                (self.mine.open_pad, self.mine.open_key) = (0, 0);
                self.mine.touch();
                self.say("Abre com RB + setinha direita, ou F6".into());
            }
        }
    }

    pub(crate) fn own_value(&self, own: Own) -> Value {
        let lang = self.lang();
        let or = |on: bool, press: Press, none: &'static str| Value::Note(if on { name(press, lang) } else { lang.text(none) });
        match own {
            Own::Preset(i) => match self.mine.presets[i] {
                Some(p) => Value::Switch(p == Preset::now(&self.toggles, &self.choices)),
                None => Value::Note(lang.text("Vazio")),
            },
            Own::Bind(i) => self.mine.binds.get(i).map_or(Value::None, |b| Value::Note(name(b.press, lang))),
            Own::OpenPad => or(self.mine.open_pad != 0, Press::Pad(self.mine.open_pad), "Normal"),
            Own::OpenKey => or(self.mine.open_key != 0, Press::Key(self.mine.open_key), "F6"),
            Own::NewBind => Value::Link(0),
            Own::Held => {
                let held = self.capture.as_ref().map_or(0, |c| c.held);
                or(held != 0, Press::Pad(held), "Aperte agora")
            }
            _ => Value::None,
        }
    }

    pub(crate) fn keys_row(&self, own: Own, chosen: bool) -> Option<Keys> {
        match own {
            Own::Field => Some(Keys::Field(self.typing.text.to_uppercase())),
            Own::Keys(line) => {
                let line = usize::from(line);
                Some(Keys::Line(line, chosen.then(|| self.typing.on(line))))
            }
            _ => None,
        }
    }

    /// Na busca, os lados andam pelas teclas. Devolve se já resolveu.
    pub(crate) fn typing_nav(&mut self, nav: Nav) -> bool {
        if let (Nav::Left | Nav::Right, Some(Kind::Own(Own::Keys(line)))) = (nav, self.chosen().map(|i| i.kind)) {
            self.typing.step(usize::from(line), nav == Nav::Right);
            return true;
        }
        false
    }

    /// Uma letra do teclado de verdade. O destaque vai para o primeiro resultado: Enter já escolhe.
    pub fn write(&mut self, c: char) -> bool {
        if !self.is_typing() || !self.typing.put(c) {
            return false;
        }
        if let Some(l) = self.levels.last_mut() {
            (l.selected, l.top) = (HEAD, 0);
        }
        self.reload();
        true
    }

    pub fn is_typing(&self) -> bool {
        self.open && self.page() == Page::Search
    }

    pub fn wrote(&self) -> &str {
        &self.typing.text
    }

    // ---- X e Y ----

    fn extra_kind(&self) -> Option<Extra> {
        let kind = self.chosen()?.kind;
        Some(match (self.page(), kind) {
            (Page::Capture, _) => return None,
            (Page::Search, _) => Extra::Erase,
            (Page::Shortcuts, Kind::Own(Own::Bind(_))) => Extra::Unbind,
            (_, Kind::Own(Own::Preset(_))) => Extra::Save,
            (Page::Favorites, _) if self.levels.last()?.selected < self.favorites_shown() => Extra::Raise,
            (Page::Recent, k) if !matches!(k, Kind::Own(_)) => Extra::Forget,
            (Page::Active, Kind::Toggle(_) | Kind::Choice(_)) => Extra::Off,
            (_, Kind::Choice(c)) if self.pick(c) != 0 && !c.is_taste() => Extra::Normal,
            _ => Extra::Search,
        })
    }

    fn favorites_shown(&self) -> usize {
        self.mine.favorites.iter().filter(|k| self.find(k).is_some()).count()
    }

    /// O nome do que X e Y fazem aqui; vazio, nada.
    pub(crate) fn hints(&self) -> [&'static str; 2] {
        let lang = self.lang();
        let y = self.chosen().is_some_and(|i| key(&i).is_some());
        [self.extra_kind().map_or("", |x| lang.text(x.label())), if y { lang.text("Favorito") } else { "" }]
    }

    /// X no controle, Delete no teclado.
    pub fn extra(&mut self) {
        let (Some(kind), Some(item)) = (self.extra_kind(), self.chosen()) else { return };
        self.buzz = Some(Buzz::Tap);
        match (kind, item.kind) {
            (Extra::Search, _) => self.enter(Page::Search),
            (Extra::Erase, _) => {
                if self.typing.put('\u{8}') {
                    self.reload();
                }
            }
            (Extra::Off | Extra::Normal, Kind::Toggle(t)) => self.toggles[t as usize] = false,
            (Extra::Off | Extra::Normal, Kind::Choice(c)) => {
                self.choices[c as usize] = 0;
                self.season.touched(c);
            }
            (Extra::Raise, _) => {
                let Some(at) = key(&item).and_then(|k| self.mine.favorites.iter().position(|f| *f == k)) else { return };
                // As que esta versão não conhece não aparecem: troca com a de cima que aparece.
                let Some(up) = (0..at).rev().find(|&i| self.find(&self.mine.favorites[i]).is_some()) else { return };
                self.mine.favorites.swap(at, up);
                self.mine.touch();
                if let Some(l) = self.levels.last_mut() {
                    l.selected = l.selected.saturating_sub(1);
                }
                self.reload();
            }
            (Extra::Forget, _) => {
                let gone = key(&item);
                self.mine.recent.retain(|k| Some(k) != gone.as_ref());
                self.mine.touch();
                self.reload();
            }
            (Extra::Save, Kind::Own(Own::Preset(i))) => {
                let now = Preset::now(&self.toggles, &self.choices);
                if now == Preset::EMPTY {
                    return self.refuse("Nada ligado para gravar");
                }
                if self.mine.presets[i].is_some_and(|p| p != now) && !self.sure_of(&format!("gravar {i}")) {
                    return;
                }
                (self.mine.presets[i], self.mine.own[i]) = (Some(now), true);
                self.mine.touch();
                self.say("Perfil gravado".into());
            }
            (Extra::Unbind, Kind::Own(Own::Bind(i))) if i < self.mine.binds.len() => {
                self.mine.binds.remove(i);
                self.mine.touch();
                self.reload();
                self.say("Atalho apagado".into());
            }
            _ => {}
        }
    }

    /// Y no controle, Home no teclado.
    pub fn favorite(&mut self) {
        if self.waiting().is_some() {
            return;
        }
        let Some(key) = self.chosen().and_then(|i| key(&i)) else {
            return self.refuse("Esta linha não vai para os favoritos");
        };
        self.buzz = Some(Buzz::Tap);
        match self.mine.favorite(&key) {
            Some(true) => self.say("Guardado nos favoritos".into()),
            Some(false) => self.say("Tirado dos favoritos".into()),
            None => return self.refuse("Os favoritos estão cheios"),
        }
        if self.page() == Page::Favorites { self.reload() } else { self.mark() }
    }

    // ---- atalhos ----

    /// Segurar Y no controle, End no teclado: um atalho para a linha escolhida.
    pub fn bind_here(&mut self) {
        if self.waiting().is_some() {
            return;
        }
        match self.chosen().and_then(|i| key(&i)) {
            Some(key) => self.ask(Target::Row(key, None)),
            None => self.refuse("Esta linha não aceita atalho"),
        }
    }

    fn ask(&mut self, target: Target) {
        if matches!(target, Target::Row(_, None)) && self.mine.binds.len() >= atalhos::MOST {
            return self.refuse("Muitos atalhos: apague um antes");
        }
        let label = match &target {
            Target::Row(key, _) => self.label_of(key),
            Target::OpenPad => "Abrir pelo controle",
            Target::OpenKey => "Abrir pelo teclado",
        };
        self.captures += 1;
        self.capture = Some(Capture { target, label, since: Instant::now(), id: self.captures, held: 0 });
        self.enter(Page::Capture);
    }

    /// O número da espera em andamento. Enquanto houver uma, nada do controle chega ao jogo.
    pub fn waiting(&self) -> Option<u32> {
        self.capture.as_ref().filter(|_| self.open).map(|c| c.id)
    }

    /// Fechar o menu ou demorar demais encerra a espera.
    pub fn settle(&mut self) {
        if self.capture.as_ref().is_some_and(|c| !self.open || c.since.elapsed() > WAIT) {
            self.end_wait();
        }
    }

    fn end_wait(&mut self) {
        self.capture = None;
        if self.page() == Page::Capture {
            self.levels.pop();
        }
        self.reload();
    }

    pub fn holding(&mut self, buttons: u32) {
        if let Some(c) = &mut self.capture {
            c.held = buttons;
        }
    }

    pub(crate) fn open_chords(&self) -> &[u32] {
        if self.mine.open_pad == 0 { &CHORDS } else { std::slice::from_ref(&self.mine.open_pad) }
    }

    /// Chegou o botão ou a tecla que estava sendo esperada.
    pub fn got(&mut self, press: Press) {
        let Some(c) = &self.capture else { return };
        if press == Press::Pad(PAD_B) || press == Press::Key(pengvin_mod::input::VK_BACK) {
            self.end_wait();
            return self.say("Cancelado".into());
        }
        let (target, lang) = (c.target.clone(), self.lang());
        if let Some(why) = self.conflict(press, &target) {
            // Continua esperando, mas só depois de soltar tudo.
            self.captures += 1;
            if let Some(c) = &mut self.capture {
                (c.id, c.since, c.held) = (self.captures, Instant::now(), 0);
            }
            return self.refuse(&why);
        }
        match (target, press) {
            (Target::OpenPad, Press::Pad(b)) => self.mine.open_pad = b,
            (Target::OpenKey, Press::Key(k)) => self.mine.open_key = k,
            (Target::Row(key, old), _) => {
                let pad = matches!(press, Press::Pad(_));
                self.mine.binds.retain(|b| {
                    Some(b) != old.as_ref() && (b.key != key || matches!(b.press, Press::Pad(_)) != pad)
                });
                self.mine.binds.push(Bind { press, key });
            }
            _ => {}
        }
        self.mine.touch();
        self.end_wait();
        if self.page() == Page::Pick {
            self.levels.pop();
            self.reload();
        }
        self.buzz = Some(Buzz::Tap);
        let done = format!("{}: {}", lang.text("Atalho gravado"), name(press, lang));
        self.say(warning(press).map_or(done, str::to_owned));
    }

    /// Por que este botão ou tecla não serve, já no idioma do menu.
    fn conflict(&self, press: Press, target: &Target) -> Option<String> {
        let lang = self.lang();
        let say = |t: &'static str| Some(lang.text(t).to_owned());
        match (target, press) {
            (Target::OpenPad, Press::Key(_)) => return say("Aqui é um botão do controle"),
            (Target::OpenKey, Press::Pad(_)) => return say("Aqui é uma tecla do teclado"),
            (Target::OpenPad, Press::Pad(b)) if b.count_ones() < 2 => return say("Use dois ou três botões juntos"),
            _ => {}
        }
        if let Some(why) = refused(press) {
            return say(why);
        }
        if let (Target::Row(..), Press::Pad(b)) = (target, press)
            && self.open_chords().iter().chain([&RESCUE]).any(|&c| clash(b, c))
        {
            return say("Parecido demais com o de abrir o menu");
        }
        if matches!(target, Target::Row(..)) && press == Press::Key(self.mine.open_key) {
            return say("Esta tecla já abre o menu");
        }
        let mine = |b: &&Bind| match (target, b.press, press) {
            (Target::Row(key, old), had, _) if b.key == *key && matches!((had, press), (Press::Pad(_), Press::Pad(_)) | (Press::Key(_), Press::Key(_))) || old.as_ref() == Some(*b) => false,
            (_, Press::Pad(a), Press::Pad(b)) => clash(a, b),
            (_, a, b) => a == b,
        };
        let other = self.mine.binds.iter().find(mine)?;
        let whose = self.label_of(&other.key);
        Some(format!("{} {}", lang.text("Parecido demais com o atalho de:"), lang.text(whose)))
    }

    /// O atalho que acabou de ser completado: o maior ganha. Devolve os botões dele.
    pub fn pad_shortcut(&mut self, buttons: u32, pressed: u32) -> u32 {
        let done = self.mine.binds.iter().filter_map(|b| match b.press {
            Press::Pad(p) if buttons & p == p && pressed & p != 0 => Some((p, b.key.clone())),
            _ => None,
        });
        let Some((bits, key)) = done.max_by_key(|d| d.0.count_ones()) else { return 0 };
        self.fire(&key);
        bits
    }

    /// Se a tecla é de um atalho; `now` diz se ela acabou de descer.
    pub fn key_shortcut(&mut self, vk: u8, now: bool) -> bool {
        let Some(b) = self.mine.binds.iter().find(|b| b.press == Press::Key(vk)) else { return false };
        if now {
            let key = b.key.clone();
            self.fire(&key);
        }
        true
    }

    fn fire(&mut self, key: &str) {
        self.buzz = Some(Buzz::Tap);
        match self.find(key) {
            Some((item, _)) => self.act(item, true),
            None => self.refuse("Este atalho é de uma opção que não existe mais"),
        }
    }

    /// Na página de escolher o alvo, a linha não é usada: só ganha um atalho.
    pub(crate) fn picking(&mut self, nav: Nav) -> bool {
        if self.page() != Page::Pick || !matches!(nav, Nav::Enter | Nav::Left | Nav::Right) {
            return false;
        }
        if nav == Nav::Enter {
            self.bind_here();
        }
        true
    }

    /// O aviso de quando o jogo fica pronto, com o jeito de abrir que vale agora.
    pub fn say_ready(&mut self) {
        let text = if self.mine.open_pad == 0 {
            "Maresia pronto. Abre com RB + setinha direita, ou F6".to_owned()
        } else {
            let lang = self.lang();
            format!("{} {}", lang.text("Maresia pronto. Abre com"), name(Press::Pad(self.mine.open_pad), lang))
        };
        self.notify(text, 7.0);
    }

    // ---- andar rápido ----

    /// O botão continua apertado há `time`: em lista longa anda cada vez mais, e para na ponta.
    pub fn held(&mut self, nav: Nav, time: Duration) {
        let count = self.items.len();
        if count <= VISIBLE || !matches!(nav, Nav::Up | Nav::Down) {
            return self.nav(nav);
        }
        let steps = match time.as_millis() {
            0..1500 => 1,
            1500..3000 => 2,
            _ => 4,
        };
        let first = usize::from(self.page() == Page::Search);
        for _ in 0..steps {
            let at = self.levels.last().map_or(0, |l| l.selected);
            if (nav == Nav::Up && at <= first) || (nav == Nav::Down && at + 1 >= count) {
                return;
            }
            self.nav(nav);
        }
    }

    pub fn edge(&mut self, last: bool) {
        let first = if self.page() == Page::Search { Typing::start() } else { 0 };
        let end = self.items.len().saturating_sub(1);
        if let Some(l) = self.levels.last_mut() {
            l.selected = if last { end } else { first };
        }
        self.fit();
    }

    /// Força dos dois motores e duração, para o controle que apertou.
    pub fn shake(&mut self) -> Option<(u16, u16, u32)> {
        let buzz = self.buzz.take()?;
        let (low, high) = match self.pick(Choice::Buzz) {
            0 => (0, 0x3800),
            1 => (0x3000, 0x7000),
            _ => return None,
        };
        Some((low, high, if buzz == Buzz::Tap { 30 } else { 90 }))
    }

    /// O que guardar no arquivo da pessoa, se mudou.
    pub fn personal(&mut self) -> Option<String> {
        self.mine.save()
    }

    pub fn load_personal(&mut self, text: &str) {
        self.mine.load(text);
        self.reload();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Página montada pelo motor, com uma linha que o catálogo não tem.
    #[test]
    fn rows_outside_the_catalogue_can_be_favorites_and_found() {
        let mut m = Menu::default();
        m.open = true;
        let row = Item { label: "Pintura rara do carro", help: "", kind: Kind::Run(Command::Clock(77)) };
        m.items = vec![row];
        m.mark();
        m.favorite();
        assert!(m.marks[0].0);
        m.enter(Page::Favorites);
        assert_eq!(m.items[0].label, row.label);
        m.nav(Nav::Enter);
        assert!(matches!(m.queue.pop_front(), Some(Command::Clock(77))));
        m.enter(Page::Search);
        "pintura rara".chars().for_each(|c| { m.write(c); });
        assert_eq!(m.items[HEAD].label, row.label);
        // Noutra sessão ela só reaparece quando a página dela for aberta de novo.
        let mut later = Menu::default();
        later.open = true;
        later.load_personal(&m.personal().unwrap());
        later.enter(Page::Favorites);
        assert_eq!(later.items[0].label, "Nenhum favorito ainda");
        assert_eq!(later.mine.favorites.len(), 1);
    }
}
