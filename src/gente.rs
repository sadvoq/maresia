//! Pessoas e animais criados pelo menu: parados, passeando, seguindo você ou atacando. A criação é a
//! mesma dos guarda-costas; os nomes dos modelos vêm de `data/peds.txt` do Kerosene (MIT).

use std::time::{Duration, Instant};

use crate::criar::{Maker, Order, erase, show};
use crate::game::{Entity, Game, NONE, distance, f, id, joaat, model_key, vector};

pub const MOST: usize = 20;
const GROUP: usize = 5;
const AGAIN: Duration = Duration::from_secs(5);
const ARMED: usize = 8;

/// Na ordem de `Choice::Kind`.
pub const KINDS: [&[&str]; 11] = [
    &["a_m_y_aa_genpop_casual_mixed_mid_00", "a_f_y_aa_genpop_casual_mixed_mid_00", "a_m_x_aa_genpopcuban_casual_mixed_mid_00", "a_f_x_aa_genpop_casual_mixed_mid_00", "a_m_x_aa_genpop_casual_mixed_mid_00"],
    &["a_m_y_aa_raver_nightlife_mixed_mid_00", "a_f_y_aa_raver_nightlife_mixed_mid_00", "a_m_x_aa_hiphop_nightlife_mixed_mid_00", "a_f_y_aa_eccentricraver_nightlife_mixed_mid_00", "a_m_y_aa_eccentricraver_nightlife_mixed_mid_00"],
    &["a_m_y_aa_basketball_sport_mixed_mid_00", "a_f_y_aa_basketball_sport_mixed_mid_00", "a_m_x_aa_motocrossrace_sport_mixed_mid_00", "a_f_y_aa_cyclist_sport_mixed_mid_00"],
    &["s_m_x_lx_policeambient_00", "s_f_x_vb_policeambient_00", "s_m_x_vc_policebike_00"],
    &["s_m_x_vc_tacticallight_00", "s_m_x_lc_tacticalheavy_00", "s_m_x_aa_armoredswat_00"],
    &["s_m_x_kc_firefighteruniform_00", "s_f_x_kc_firefighteruniform_00"],
    &["s_m_x_aa_emt_00", "s_f_x_aa_emt_00"],
    &["s_m_x_aa_navycombat_00", "s_m_x_aa_coastguardtacticalheavy_00", "s_m_x_aa_coastguardtacticallight_00"],
    &["g_m_m_san4san_00", "g_f_m_san4san_00", "g_m_m_guardia_00", "g_m_m_kingfishers_00"],
    &["ag_beuz_m_00", "ag_beuz_f_00", "ag_beuz_m_01"],
    &["cs_jimmy_de_santa"],
];

/// Nome, modelo e se vive na água.
pub const ANIMALS: [(&str, &str, bool); 40] = [
    ("Cachorro caramelo", "crm_dog_carolina_m_00", false),
    ("Pastor alemão", "crm_dog_shepherdgerman_m_00", false),
    ("Rottweiler", "crm_dog_rottweiler_m_00", false),
    ("Buldogue francês", "crm_dog_bulldogfrench_m_00", false),
    ("Chihuahua", "crm_dog_chihuahua_m_00", false),
    ("Gato", "crm_cat_domestic_m_00", false),
    ("Cavalo", "crm_horse_generic_m_00", false),
    ("Vaca", "crm_cattle_holstein_f_00", false),
    ("Porco", "crm_pig_yorkshireamerican_m_00", false),
    ("Cabra", "crm_goat_alpine_m_00", false),
    ("Ovelha", "crm_sheep_coastgulf_m_00", false),
    ("Galinha", "crb_chicken_leghorn_f_00", false),
    ("Jacaré", "crr_alligator_american_m_00", false),
    ("Jacaré de duas cabeças", "crr_alligator_twohead_m_00", false),
    ("Crocodilo", "crr_crocodile_american_m_00", false),
    ("Pantera", "crm_panther_florida_m_00", false),
    ("Pantera negra", "crm_panther_black_m_00", false),
    ("Tigre", "crm_tiger_bengal_m_00", false),
    ("Urso", "crm_bear_blackamerican_m_00", false),
    ("Urso polar", "crm_bear_polar_m_00", false),
    ("Javali", "crm_boar_wild_m_00", false),
    ("Chimpanzé", "crm_chimpanzee_western_m_00", false),
    ("Macaco-prego", "crm_monkey_capuchinwhiteheaded_m_00", false),
    ("Veado", "crm_deer_whitetailed_m_00", false),
    ("Raposa", "crm_fox_redamerican_m_00", false),
    ("Guaxinim", "crm_raccoon_northern_m_00", false),
    ("Iguana", "crr_iguana_green_m_00", false),
    ("Cobra píton", "crr_snake_pythonburmese_m_00", false),
    ("Tartaruga", "crr_tortoise_gopher_m_00", false),
    ("Flamingo", "crb_flamingo_american_m_00", false),
    ("Pavão", "crb_peafowl_indian_m_00", false),
    ("Dodô", "crb_dodo_generic_f_00", false),
    ("Tubarão-tigre", "crf_shark_tiger_m_00", true),
    ("Tubarão-martelo", "crf_shark_hammerheadgreat_m_00", true),
    ("Golfinho", "crm_dolphin_bottlenosecommon_m_00", true),
    ("Orca", "crm_whale_orca_m_00", true),
    ("Baleia jubarte", "crm_whale_humpback_m_00", true),
    ("Peixe-boi", "crm_manatee_florida_m_00", true),
    ("Arraia gigante", "crf_ray_mantaoceanicgiant_m_00", true),
    ("Tartaruga marinha", "crr_turtle_seagreen_m_00", true),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mood {
    Still,
    Wander,
    Friend,
    Foe,
}

impl Mood {
    fn of(tag: usize) -> Self {
        [Self::Still, Self::Wander, Self::Friend, Self::Foe][tag % 4]
    }
}

struct One {
    e: Entity,
    mood: Mood,
    ordered: Instant,
}

#[derive(Default)]
pub struct People {
    maker: Maker,
    made: Vec<One>,
    count: usize,
}

impl People {
    fn room(&self) -> usize {
        MOST.saturating_sub(self.made.len() + self.maker.waiting())
    }

    /// `mood` na ordem de `Choice::Mood`.
    pub fn person(&mut self, g: &Game, me: Entity, kind: usize, mood: usize, armed: bool, group: bool) -> String {
        let many = if group { GROUP } else { 1 };
        if self.room() < many {
            return format!("São no máximo {MOST}: apague alguém antes");
        }
        let names = KINDS[kind];
        for i in 0..many {
            let key = model_key(names[self.count % names.len()]);
            self.count = self.count.wrapping_add(1);
            let side = (i as f32 - (many - 1) as f32 / 2.0) * 1.4;
            let Some((at, heading)) = ahead(g, me, 4.0, side) else { return "Personagem indisponível agora".into() };
            self.maker.push(Order { key, ped: true, at, heading, loose: false, tag: mood | usize::from(armed) * ARMED });
        }
        if group { "Criando o grupo..." } else { "Criando uma pessoa..." }.into()
    }

    pub fn animal(&mut self, g: &Game, me: Entity, which: usize, mood: usize) -> String {
        if self.room() == 0 {
            return format!("São no máximo {MOST}: apague alguém antes");
        }
        let (name, model, swims) = ANIMALS[which];
        let away = if swims { 12.0 } else { 4.0 };
        let Some((mut at, heading)) = ahead(g, me, away, 0.0) else { return "Personagem indisponível agora".into() };
        if swims {
            let Some(water) = g.water_z(at[0], at[1]) else { return "Olhe para a água para criar este animal".into() };
            at[2] = water - 1.5;
        }
        self.maker.push(Order { key: model_key(model), ped: true, at, heading, loose: false, tag: mood });
        format!("Criando {name}...")
    }

    pub fn undo(&mut self, g: &Game) -> String {
        while let Some(one) = self.made.pop() {
            if erase(g, one.e) {
                return "Apagado".into();
            }
        }
        "Nada para apagar".into()
    }

    pub fn clear(&mut self, g: &Game) -> String {
        let waiting = self.maker.waiting() > 0;
        self.maker.cancel();
        let gone = self.made.drain(..).filter(|o| erase(g, o.e)).count();
        if gone == 0 && !waiting { "Nada para apagar" } else { "Tudo apagado" }.into()
    }

    /// Carregando: quem ainda existir quando você voltar continua na lista e pode ser apagado.
    pub fn lost(&mut self) {
        self.maker.cancel();
    }

    /// Roda em toda chamada da thread de script.
    pub fn make_tick(&mut self, g: &Game, me: Entity) -> Option<String> {
        let (order, made) = self.maker.tick(g)?;
        let e = match made {
            Ok(e) => e,
            Err(why) => {
                // Sem insistir: o resto do grupo falharia igual.
                self.maker.cancel();
                return Some(why.into());
            }
        };
        show(g, e);
        let mood = Mood::of(order.tag);
        prepare(g, me, e, mood, order.tag & ARMED != 0);
        self.made.push(One { e, mood, ordered: Instant::now() });
        command(g, me, e, mood);
        (self.maker.waiting() == 0).then(|| format!("Prontos: {} de {MOST}", self.made.len()))
    }

    /// Umas duas vezes por segundo: quem segue e quem ataca precisa ser lembrado.
    pub fn orders(&mut self, g: &Game, me: Entity) {
        if self.made.is_empty() {
            return;
        }
        self.made.retain(|o| g.exists(o.e));
        let Some(here) = g.coords(me) else { return };
        for o in &mut self.made {
            if !matches!(o.mood, Mood::Friend | Mood::Foe) || o.ordered.elapsed() < AGAIN || g.is(id::DEAD, o.e) {
                continue;
            }
            if o.mood == Mood::Friend && g.coords(o.e).is_none_or(|at| distance(at, here) < 5.0) {
                continue;
            }
            o.ordered = Instant::now();
            command(g, me, o.e, o.mood);
        }
    }
}

/// Um lugar no chão à sua frente, virado para você.
fn ahead(g: &Game, me: Entity, away: f32, side: f32) -> Option<([f32; 3], f32)> {
    let ([x, y, z], h) = (g.coords(me)?, g.float(id::HEADING, &me)?);
    let away = if g.vehicle(me) == NONE { away } else { away + 5.0 };
    let (sin, cos) = h.sin_cos();
    let (x, y) = (x - sin * away + cos * side, y + cos * away + sin * side);
    // Uma marquise ou um buraco: fica na sua altura.
    let ground = g.ground_z(x, y, z + 2.0).filter(|gz| (gz + 1.0 - z).abs() < 4.0);
    Some(([x, y, ground.map_or(z, |gz| gz + 1.0)], h + std::f32::consts::PI))
}

pub(crate) fn prepare(g: &Game, me: Entity, e: Entity, mood: Mood, armed: bool) {
    // Modelos de polícia vêm com funções próprias: sem elas, só fazem o que você escolheu.
    g.on(id::LAW, e, &[0]);
    if mood == Mood::Friend
        && let Some([side, _]) = g.0.call(id::SIDE, &me)
        && side & 0xFFFF_FFFF != 0
    {
        g.on(id::SET_SIDE, e, &[side & 0xFFFF_FFFF]);
        g.on(id::SET_HOME_SIDE, e, &[side & 0xFFFF_FFFF]);
    }
    if mood != Mood::Wander {
        g.on(id::CALM, e, &[1]);
    }
    if mood == Mood::Foe {
        for flag in [5, 46] {
            g.on(id::COMBAT_FLAG, e, &[flag, 1]);
        }
    }
    if armed {
        let set = u64::from(joaat("LOADOUT_CHEAT_BASIC_WEAPONS"));
        g.on(id::LOADOUT, e, &[set, u64::from(joaat("loadout"))]);
    }
}

pub(crate) fn command(g: &Game, me: Entity, e: Entity, mood: Mood) {
    match mood {
        Mood::Still => g.on(id::STAND, e, &[3_600_000]),
        Mood::Wander => g.on(id::WANDER, e, &[f(10.0), 10]),
        Mood::Friend => {
            let off = vector([1.5, -1.5, 0.0]);
            g.on(id::FOLLOW, e, &[me[0], me[1], off[0], off[1], f(3.0), u64::from(u32::MAX), f(0.75), 1, 0, 0, 0, 0])
        }
        Mood::Foe => g.on(id::FIGHT, e, &[me[0], me[1], 0, 0, 0, 0]),
    };
}
