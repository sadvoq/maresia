//! Favoritos, busca, recentes, perfis e atalhos, sem o jogo.

use std::time::{Duration, Instant};

use maresia::PadState;
use maresia::menu::*;
use maresia::teclas::press;
use pengvin_mod::input::*;

struct Hands {
    pad: PadState,
    menu: Menu,
    now: Instant,
}

impl Hands {
    fn new() -> Self {
        Self { pad: PadState::default(), menu: Menu::default(), now: Instant::now() }
    }
    fn open() -> Self {
        let mut h = Self::new();
        h.menu.open = true;
        h
    }
    /// Os botões ficam assim por `ms`; devolve o que o jogo não vê no fim.
    fn hold(&mut self, buttons: u32, ms: u64) -> u32 {
        let mut mask = self.pad.poll(0, buttons, self.now, &mut self.menu);
        for _ in 0..ms / 16 {
            self.now += Duration::from_millis(16);
            mask = self.pad.poll(0, buttons, self.now, &mut self.menu);
        }
        mask
    }
    fn tap(&mut self, buttons: u32) {
        self.hold(buttons, 50);
        self.hold(0, 50);
    }
    fn key(&mut self, vk: u8) -> bool {
        press(&mut self.menu, vk, true, 0)
    }
    fn view(&self) -> View {
        self.menu.view().unwrap()
    }
    fn labels(&self) -> Vec<&'static str> {
        self.view().rows.iter().map(|r| r.label).collect()
    }
    fn go(&mut self, label: &str) {
        for _ in 0..self.view().total {
            let v = self.view();
            if v.rows[v.selected - v.top].label == label {
                return;
            }
            self.menu.nav(Nav::Down);
        }
        panic!("sem {label}: {:?}", self.labels());
    }
    fn enter(&mut self, path: &[&str]) {
        for p in path {
            self.go(p);
            self.tap(PAD_A);
        }
    }
    fn status(&self) -> String {
        self.view().status.unwrap_or_default()
    }
    fn reborn(&mut self) -> Self {
        let mut h = Self::open();
        h.menu.load_personal(&self.menu.personal().expect("mudou"));
        h
    }
}

#[test]
fn favorites_keep_any_row_and_survive_a_restart() {
    let mut h = Hands::open();
    h.enter(&["Favoritos"]);
    assert_eq!(h.labels()[0], "Nenhum favorito ainda");
    h.tap(PAD_Y);
    assert!(h.status().contains("não vai"));
    h.tap(PAD_B);
    h.enter(&["Veículos", "Criar veículo", "Super esportivos"]);
    h.menu.nav(Nav::Down);
    let car = h.labels()[1];
    h.tap(PAD_Y);
    assert!(h.view().rows[1].favorite);
    h.tap(PAD_B);
    h.tap(PAD_B);
    h.tap(PAD_B);
    h.enter(&["Jogador"]);
    h.tap(PAD_Y);
    let mut h = h.reborn();
    h.enter(&["Favoritos"]);
    assert_eq!(h.labels()[..2], [car, "Imortal"]);
    assert_eq!(h.view().rows[0].value, Value::Note("Veículos"));
    assert!(h.view().car.is_some(), "a foto aparece aqui também");
    h.tap(PAD_A);
    assert!(matches!(h.menu.queue.pop_front(), Some(Command::Spawn(v)) if v.name == car));
    // X sobe, Y tira.
    h.menu.nav(Nav::Down);
    h.tap(PAD_X);
    assert_eq!(h.labels()[..2], ["Imortal", car]);
    h.tap(PAD_A);
    assert!(h.menu.on(Toggle::God));
    h.tap(PAD_Y);
    assert_eq!(h.labels()[0], car);
}

#[test]
fn an_unknown_favorite_is_kept_but_not_shown() {
    let mut h = Hands::open();
    h.menu.load_personal("favorito = faz:Inventado(3)\nfavorito = t:God\nlixo\natalho = controle zz x\nperfil9 = God\nperfil3 = Nada, Jump:99, Fly\n");
    h.enter(&["Favoritos"]);
    assert_eq!(h.labels()[..2], ["Imortal", "Buscar em tudo"]);
    h.tap(PAD_Y);
    assert!(h.menu.personal().unwrap().contains("faz:Inventado(3)"));
}

#[test]
fn search_types_on_screen_without_accents_in_both_languages() {
    let mut h = Hands::open();
    h.tap(PAD_X);
    assert_eq!(h.view().title, "Buscar em tudo");
    // Começa no Q; "p" fica uma tecla para a esquerda, dando a volta.
    h.tap(PAD_DPAD_LEFT);
    h.tap(PAD_A);
    assert_eq!(h.menu.wrote(), "p");
    h.tap(PAD_X);
    assert_eq!(h.menu.wrote(), "");
    for (text, want) in [("policia", "Polícia te ignora"), ("never wanted", "Nunca procurado"), ("god", ""), ("ak47", "")] {
        while h.menu.write('\u{8}') {}
        text.chars().for_each(|c| assert!(h.menu.write(c)));
        let found: Vec<_> = h.menu.view().unwrap().rows.iter().skip(5).map(|r| r.label).collect();
        assert!(want.is_empty() || found.contains(&want), "{text}: {found:?}");
        println!("{text}: {found:?}");
    }
    while h.menu.write('\u{8}') {}
    "zzqx".chars().for_each(|c| assert!(h.menu.write(c)));
    assert_eq!(h.labels()[5], "Nada encontrado");
    h.tap(PAD_B);
    assert!(h.view().root);
}

#[test]
fn a_real_keyboard_types_straight_and_enter_picks_the_first() {
    let mut h = Hands::open();
    assert!(!h.key(VK_W), "fora da busca, as letras são do jogo");
    assert!(h.key(VK_DELETE));
    "IMORTAL".bytes().for_each(|c| assert!(h.key(c)));
    h.key(VK_RETURN);
    assert!(h.menu.on(Toggle::God));
    for _ in 0..7 { h.key(VK_BACK); }
    assert!(h.menu.is_typing());
    h.key(VK_BACK);
    assert!(h.view().root && !h.key(VK_I));
}

#[test]
fn recent_and_active_list_what_was_used_and_what_is_on() {
    let mut h = Hands::open();
    h.enter(&["Jogador", "Curar"]);
    h.enter(&["Colete"]);
    h.enter(&["Imortal"]);
    h.tap(PAD_B);
    h.enter(&["Favoritos", "Recentes"]);
    assert_eq!(h.labels(), ["Colete", "Curar", "Limpar recentes"]);
    h.tap(PAD_X);
    assert_eq!(h.labels(), ["Curar", "Limpar recentes"]);
    h.enter(&["Limpar recentes"]);
    assert_eq!(h.labels(), ["Nada usado ainda"]);
    h.tap(PAD_B);
    h.enter(&["Ligado agora"]);
    assert_eq!(h.labels(), ["Desligar tudo", "Imortal"]);
    h.go("Imortal");
    h.tap(PAD_X);
    assert!(!h.menu.on(Toggle::God));
}

#[test]
fn pages_remember_the_row() {
    let mut h = Hands::open();
    h.enter(&["Jogador"]);
    h.go("Super pulo");
    h.tap(PAD_B);
    h.tap(PAD_A);
    let v = h.view();
    assert_eq!(v.rows[v.selected - v.top].label, "Super pulo");
}

#[test]
fn no_way_back_asks_twice() {
    let mut h = Hands::open();
    h.enter(&["Dinheiro", "Esvaziar a carteira"]);
    assert!(h.menu.queue.is_empty() && h.status().contains("de novo"));
    h.tap(PAD_A);
    assert!(matches!(h.menu.queue.pop_front(), Some(Command::Cash(-20_000))));
}

#[test]
fn profiles_switch_save_and_come_back() {
    let mut h = Hands::open();
    h.menu.choices[Choice::Theme as usize] = 2;
    h.menu.toggles[Toggle::Fly as usize] = true;
    h.enter(&["Favoritos", "Perfis", "Meu perfil 1"]);
    assert!(h.status().contains("vazio"));
    h.tap(PAD_X);
    let mut h = h.reborn();
    h.menu.choices[Choice::Theme as usize] = 2;
    h.enter(&["Favoritos", "Perfis", "Passeio"]);
    assert!(h.menu.on(Toggle::NeverWanted) && !h.menu.on(Toggle::Fly));
    h.enter(&["Meu perfil 1"]);
    assert!(h.menu.on(Toggle::Fly) && !h.menu.on(Toggle::God));
    assert_eq!(h.menu.pick(Choice::Theme), 2, "o perfil não mexe nos gostos");
    h.tap(PAD_A);
    assert!(!h.menu.on(Toggle::Fly), "de novo desliga");
    // Gravar por cima pergunta antes.
    h.menu.toggles[Toggle::God as usize] = true;
    h.tap(PAD_X);
    assert!(h.status().contains("de novo"));
    h.tap(PAD_X);
    assert!(h.status().contains("gravado"));
}

#[test]
fn a_pad_shortcut_works_closed_and_never_leaks() {
    let mut h = Hands::open();
    h.enter(&["Jogador"]);
    h.hold(PAD_Y, 700);
    assert!(h.menu.waiting().is_some());
    assert_eq!(h.hold(PAD_Y, 100), PAD_ALL_BUTTONS, "esperando, nada chega ao jogo");
    h.hold(0, 20);
    // Parecido com o de abrir: continua esperando.
    h.tap(PAD_RIGHT_SHOULDER);
    assert!(h.menu.waiting().is_some() && h.status().contains("abrir o menu"), "{}", h.status());
    h.hold(0, 20);
    h.hold(PAD_LEFT_SHOULDER, 50);
    h.hold(PAD_LEFT_SHOULDER | PAD_X, 50);
    assert_eq!(h.view().rows[0].value, Value::Note("LB + X"));
    h.hold(PAD_X, 20);
    h.hold(0, 20);
    assert_eq!((h.menu.waiting(), h.status().as_str()), (None, "Atalho gravado: LB + X"));
    assert_eq!(h.view().title, "Jogador");
    let mut h = h.reborn();
    h.menu.open = false;
    assert_eq!(h.hold(PAD_LEFT_SHOULDER, 50), 0);
    assert_eq!(h.hold(PAD_LEFT_SHOULDER | PAD_X, 500), PAD_LEFT_SHOULDER | PAD_X);
    assert!(h.menu.on(Toggle::God), "uma vez só, mesmo segurando");
    assert_eq!(h.menu.toasts().last().unwrap().text, "Imortal: ligado");
    assert_eq!(h.hold(PAD_X, 50), PAD_X);
    assert_eq!(h.hold(0, 20), 0);
    assert_eq!(h.hold(PAD_X, 20), 0, "sozinho, o X é do jogo");
}

#[test]
fn waiting_gives_up_when_the_menu_closes_or_b_cancels() {
    let mut h = Hands::open();
    h.enter(&["Jogador"]);
    h.hold(PAD_Y, 700);
    h.hold(0, 20);
    h.tap(PAD_B);
    assert!(h.menu.waiting().is_none() && h.menu.open);
    h.hold(PAD_Y, 700);
    h.menu.open = false;
    h.hold(0, 20);
    assert_eq!(h.hold(PAD_A, 20), 0);
    h.menu.open = true;
    assert_eq!(h.view().title, "Jogador");
}

#[test]
fn the_open_buttons_change_and_the_rescue_always_works() {
    let mut h = Hands::open();
    h.enter(&["Favoritos", "Atalhos", "Abrir pelo controle"]);
    h.hold(0, 20);
    h.tap(PAD_LEFT_THUMB);
    assert!(h.status().contains("dois ou três"));
    h.hold(0, 20);
    h.tap(PAD_LEFT_THUMB | PAD_RIGHT_THUMB);
    assert!(h.status().starts_with("Atalho gravado"), "{}", h.status());
    let mut h = h.reborn();
    h.menu.open = false;
    h.tap(PAD_RIGHT_SHOULDER | PAD_DPAD_RIGHT);
    assert!(!h.menu.open);
    assert_ne!(h.hold(PAD_LEFT_THUMB | PAD_RIGHT_THUMB, 50) & PAD_LEFT_THUMB, 0);
    assert!(h.menu.open);
    h.hold(0, 20);
    h.menu.open = false;
    h.hold(PAD_RIGHT_SHOULDER | PAD_VIEW, 1500);
    assert!(!h.menu.open);
    h.hold(PAD_RIGHT_SHOULDER | PAD_VIEW, 700);
    assert!(h.menu.open);
    h.hold(0, 20);
    assert_eq!(h.menu.waiting(), None);
}

#[test]
fn a_key_shortcut_runs_and_reserved_keys_are_refused() {
    let mut h = Hands::open();
    h.enter(&["Jogador"]);
    h.go("Curar");
    assert!(h.key(VK_END) && h.key(VK_W));
    assert!(h.menu.waiting().is_some() && h.status().contains("andar"));
    h.key(VK_G);
    assert!(h.menu.waiting().is_none());
    h.menu.open = false;
    assert!(h.key(VK_G) && !h.key(VK_H));
    assert!(matches!(h.menu.queue.pop_front(), Some(Command::Heal)));
    // Repetir segurando não repete a ação, e a tecla segue escondida do jogo.
    assert!(press(&mut h.menu, VK_G, true, 3) && press(&mut h.menu, VK_G, false, 0));
    assert!(h.menu.queue.is_empty());
}

#[test]
fn holding_down_speeds_up_and_stops_at_the_end() {
    let mut h = Hands::open();
    h.enter(&["Teleporte", "Vice City", "Lojas"]);
    let total = h.view().total;
    h.hold(PAD_DPAD_DOWN, 6000);
    assert_eq!(h.view().selected, total - 1, "não dá a volta segurando");
    h.hold(0, 20);
    h.tap(PAD_DPAD_DOWN);
    assert_eq!(h.view().selected, 0);
    let first = |h: &Hands| { let v = h.view(); v.rows[v.selected - v.top].label.chars().next() };
    let was = first(&h);
    h.tap(PAD_DPAD_RIGHT);
    assert!(h.view().selected >= 1 && first(&h) >= was);
    h.tap(PAD_DPAD_LEFT);
    assert_eq!(h.view().selected, 0);
}

/// O arquivo de opções da versão anterior continua valendo inteiro.
#[test]
fn old_options_file_still_loads() {
    let mut m = Menu::default();
    m.load_prefs("PaintBoth = 1\nRemember = 1\nGod = 1\nTheme = 2\nLanguage = 1\nJump = 3\n");
    assert!(m.on(Toggle::God) && m.on(Toggle::Remember) && m.on(Toggle::PaintBoth));
    assert_eq!((m.pick(Choice::Theme), m.pick(Choice::Jump), m.pick(Choice::Buzz)), (2, 3, 0));
    assert!(m.personal().is_none(), "nada a gravar sem mudar nada");
}

/// Todo recado do menu tem inglês.
#[test]
fn every_message_has_english() {
    let source = include_str!("../src/pessoal.rs").split("#[cfg(test)]").next().unwrap().to_owned() + include_str!("../src/atalhos.rs");
    let mut missing = Vec::new();
    for text in source.split('"').skip(1).step_by(2) {
        let plain = text.contains(' ') && text.chars().next().is_some_and(char::is_uppercase) && !text.contains('{')
            && !["Num ", "Caps", "Tecla ", "LB "].iter().any(|p| text.starts_with(p));
        if plain && maresia::idioma::english(text).is_none() { missing.push(text) }
    }
    assert!(missing.is_empty(), "{missing:#?}");
}

#[test]
fn the_search_is_quick() {
    let mut m = Menu::default();
    m.open = true;
    let t = Instant::now();
    m.extra();
    m.write('x');
    println!("montar o catálogo e buscar: {:?}", t.elapsed());
    m.write('\u{8}');
    let t = Instant::now();
    "vice".chars().for_each(|c| {
        let t = Instant::now();
        m.write(c);
        println!("{c}: {:?}, {} linhas", t.elapsed(), m.view().unwrap().total);
    });
    println!("quatro letras: {:?}", t.elapsed());
}

#[test]
fn the_open_key_is_still_a_letter_in_the_search() {
    let mut h = Hands::new();
    h.menu.load_personal("abrir_tecla = 4d\n");
    assert!(h.key(b'M') && h.menu.open);
    h.menu.extra();
    assert!(h.menu.is_typing());
    assert!(h.key(b'M') && h.menu.open);
    assert_eq!(h.menu.wrote(), "m");
    h.key(VK_BACK);
    h.key(VK_BACK);
    assert!(h.key(b'M') && !h.menu.open);
}
