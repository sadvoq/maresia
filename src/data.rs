//! Listas do menu: armas, lugares e climas.

use std::sync::LazyLock;

pub const WEATHERS: [(&str, &str); 16] = [
    ("Sol", "am_sunny"),
    ("Céu limpo", "am_clear"),
    ("Poucas nuvens", "am_scattered_clouds"),
    ("Nublado", "am_clouds"),
    ("Fechado", "am_overcast"),
    ("Bruma", "am_haze"),
    ("Névoa leve", "am_misty"),
    ("Neblina", "am_fog"),
    ("Garoa", "am_drizzle"),
    ("Pancada de chuva", "am_shower"),
    ("Chuva", "am_rain"),
    ("Chuva forte", "am_heavyrain"),
    ("Tempestade de raios", "am_thunder_storm"),
    ("Tempestade tropical", "am_tropical_storm"),
    ("Furacão", "am_hurricane"),
    ("Tempestade de areia", "sandstorm"),
];

/// Categorias do catálogo do jogo, na ordem dos números em `armas.txt`.
pub const WEAPON_CATS: [&str; 15] = [
    "Pistolas",
    "Revólveres",
    "Submetralhadoras",
    "Fuzis de assalto",
    "Rifles",
    "Escopetas",
    "Rifles de precisão",
    "Metralhadoras",
    "Lançadores",
    "Armas especiais",
    "Arremesso",
    "Facas e lâminas",
    "Tacos e ferramentas",
    "Esporte e brinquedos",
    "Acessórios",
];

pub struct Weapon {
    pub hash: u32,
    pub cat: u8,
    pub name: &'static str,
}

pub static WEAPONS: LazyLock<Vec<Weapon>> = LazyLock::new(|| {
    include_str!("../data/armas.txt")
        .lines()
        .filter_map(|line| {
            let mut p = line.splitn(3, '|');
            let hash = u32::from_str_radix(p.next()?, 16).ok()?;
            let cat: u8 = p.next()?.parse().ok()?;
            let name = p.next()?;
            // As duas últimas categorias (história e escondidas) ficam de fora.
            (usize::from(cat) < WEAPON_CATS.len()).then_some(Weapon { hash, cat, name })
        })
        .collect()
});

pub struct Place {
    pub at: [f32; 3],
    pub name: &'static str,
}

pub struct Group {
    pub label: &'static str,
    pub places: Vec<Place>,
}

pub struct Region {
    pub label: &'static str,
    pub groups: Vec<Group>,
}

fn region_label(raw: &'static str) -> &'static str {
    match raw {
        "Counties & Wilderness" => "Interior e natureza",
        "Keys & Islands" => "Ilhas",
        "Towns" => "Cidades menores",
        other => other,
    }
}

fn group_label(raw: &'static str) -> &'static str {
    match raw {
        "Businesses & Other" => "Empresas e outros",
        "Emergency & Government" => "Polícia, hospital e governo",
        "Entertainment & Leisure" => "Diversão e lazer",
        "Food & Drink" => "Comida e bebida",
        "Gas Stations" => "Postos de gasolina",
        "Homes & Apartments" => "Casas e apartamentos",
        "Hotels & Motels" => "Hotéis e motéis",
        "Industrial & Utilities" => "Indústria",
        "Nature & Landmarks" => "Natureza e pontos famosos",
        "Services" => "Serviços",
        "Shops" => "Lojas",
        "Transport" => "Transporte",
        other => other,
    }
}

pub static REGIONS: LazyLock<Vec<Region>> = LazyLock::new(|| {
    let mut regions: Vec<Region> = Vec::new();
    for line in include_str!("../data/lugares.txt").lines() {
        let p: Vec<&'static str> = line.splitn(6, '|').collect();
        let [x, y, z, region, group, name] = p[..] else { continue };
        let (Ok(x), Ok(y), Ok(z)) = (x.parse(), y.parse(), z.parse()) else { continue };
        let (region, group) = (region_label(region), group_label(group));
        let r = match regions.iter().position(|r| r.label == region) {
            Some(i) => i,
            None => {
                regions.push(Region { label: region, groups: Vec::new() });
                regions.len() - 1
            }
        };
        let groups = &mut regions[r].groups;
        let g = match groups.iter().position(|g| g.label == group) {
            Some(i) => i,
            None => {
                groups.push(Group { label: group, places: Vec::new() });
                groups.len() - 1
            }
        };
        groups[g].places.push(Place { at: [x, y, z], name });
    }
    for r in &mut regions {
        r.groups.sort_by_key(|g| g.label);
        for g in &mut r.groups {
            g.places.sort_by_key(|p| p.name);
        }
    }
    regions
});

/// Um arquivo do usuário, mesmo com bytes estragados; um enorme não é nosso e fica de fora.
pub fn read_text(file: &std::path::Path) -> Option<String> {
    const BIGGEST: u64 = 1024 * 1024;
    std::fs::metadata(file).ok().filter(|m| m.is_file() && m.len() <= BIGGEST)?;
    Some(String::from_utf8_lossy(&std::fs::read(file).ok()?).into_owned())
}
