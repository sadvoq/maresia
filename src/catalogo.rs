//! Tudo o que o menu tem, numa lista só: é por ela que favoritos, busca, recentes e atalhos acham
//! uma linha. A chave de cada linha não depende da posição, porque as listas mudam.

use std::collections::HashMap;
use std::sync::LazyLock;

use crate::busca::plain;
use crate::data::{REGIONS, WEAPON_CATS, WEATHERS};
use crate::idioma::Lang;
use crate::menu::{Command, Item, Kind, Own, Page};
use crate::paint::COLOURS;

pub struct Entry {
    pub item: Item,
    /// A categoria do menu principal onde ela mora.
    pub home: &'static str,
    /// Nome nos dois idiomas, sem acento, para a busca; e o resto do que descreve a linha.
    pub names: [String; 2],
    /// Os nomes sem espaço: "ak47" acha "AK-47".
    pub joined: [String; 2],
    pub rest: String,
}

pub struct Catalogue {
    pub entries: Vec<Entry>,
    index: HashMap<String, usize>,
}

impl Catalogue {
    pub fn find(&self, key: &str) -> Option<&Entry> {
        self.index.get(key).map(|&i| &self.entries[i])
    }
}

/// Montado uma vez, em `init`, antes de o jogo rodar.
pub fn all() -> &'static Catalogue {
    static ALL: LazyLock<Catalogue> = LazyLock::new(build);
    &ALL
}

fn page_key(page: Page) -> String {
    match page {
        Page::GunList(c) => format!("GunList {}", WEAPON_CATS[usize::from(c)]),
        Page::Region(r) => format!("Region {}", REGIONS[r].label),
        Page::Places(r, g) => format!("Places {} {}", REGIONS[r].label, REGIONS[r].groups[g].label),
        other => format!("{other:?}"),
    }
}

/// O nome estável de uma linha; `None` para o que não dá para guardar.
pub fn key(item: &Item) -> Option<String> {
    Some(match item.kind {
        Kind::Toggle(t) => format!("t:{t:?}"),
        Kind::Choice(c) => format!("c:{c:?}"),
        Kind::Link(p) => format!("pagina:{}", page_key(p)),
        Kind::Own(Own::Preset(i)) => format!("perfil:{i}"),
        Kind::Own(_) => return None,
        Kind::Run(c) => match c {
            Command::GiveWeapon(hash, _) => format!("arma:{hash:08X}"),
            Command::Spawn(v) => format!("carro:{}", v.model),
            Command::Place(at, name) => format!("lugar:{name}@{:.0},{:.0}", at[0], at[1]),
            Command::Spot(at, name) => format!("salvo:{name}@{:.0},{:.0}", at[0], at[1]),
            Command::Paint(i) => format!("cor:{}", COLOURS.get(i)?.0),
            Command::Weather(i) => format!("clima:{}", WEATHERS.get(i)?.1),
            Command::Become(who) => format!("pessoa:{}", who.model),
            other => format!("faz:{other:?}"),
        },
    })
}

fn build() -> Catalogue {
    let mut all = Catalogue { entries: Vec::new(), index: HashMap::new() };
    // Página, categoria e o caminho até ela, já nos dois idiomas.
    let mut pages: Vec<(Page, &'static str, String)> = vec![(Page::Root, "", String::new())];
    let mut at = 0;
    while at < pages.len() {
        let (page, home, path) = pages[at].clone();
        at += 1;
        for item in page.items() {
            let home = if page == Page::Root { item.label } else { home };
            let english = Lang::English.text(item.label);
            if let Kind::Link(to) = item.kind
                && !pages.iter().any(|p| p.0 == to)
            {
                pages.push((to, home, format!("{path} {} {english}", item.label)));
            }
            let Some(key) = key(&item) else { continue };
            if all.index.contains_key(&key) {
                continue;
            }
            all.index.insert(key, all.entries.len());
            let rest = format!("{path} {} {}", item.help, Lang::English.text(item.help));
            let names = [plain(item.label), plain(english)];
            let joined = names.each_ref().map(|n| n.replace(' ', ""));
            all.entries.push(Entry { item, home, names, joined, rest: plain(&rest) });
        }
    }
    all
}
