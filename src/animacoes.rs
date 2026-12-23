//! Animações: cenas prontas do jogo, chamadas pelo número. A lista vem do Kerosene (`anims_data.h`, MIT).
//! Param quando você anda, entra num veículo ou pede; nada fica gravado no save.

use crate::corpo::n;
use crate::game::{Entity, Game, NONE, f, id};

/// Fazer a cena no lugar onde a pessoa está.
pub const PLAY: u64 = 0xEDD6_EAB0_ADB4_ABC9;
pub const PLAYING: u64 = 0x7F07_AEBC_A854_B5CF;

/// Para quem o jogo tem a cena.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum For {
    All,
    Men,
    Women,
}

pub struct Scene {
    pub name: &'static str,
    pub en: &'static str,
    pub hash: u32,
    pub fits: For,
}

/// Uma categoria: nome, ajuda e os dois em inglês.
pub struct Group {
    pub name: &'static str,
    pub help: &'static str,
    pub en: [&'static str; 2],
    pub scenes: &'static [Scene],
}

const fn s(hash: u32, name: &'static str, en: &'static str, fits: For) -> Scene {
    Scene { name, en, hash, fits }
}

/// O analógico ainda pode estar voltando ao centro quando o menu fecha.
const GRACE: f32 = 0.4;
/// Prazo para o jogo começar a cena.
const START: f32 = 3.0;

#[derive(Default)]
pub struct Anims {
    ped: Entity,
    time: f32,
    look_at: f32,
    seen: bool,
    last: Option<u32>,
}

impl Anims {
    pub fn on(&self) -> bool {
        self.ped != NONE
    }

    pub fn play(&mut self, g: &Game, me: Entity, hash: u32) -> &'static str {
        if g.vehicle(me) != NONE {
            return "Saia do veículo antes";
        }
        if g.is(id::DEAD, me) || g.is(n::RAGDOLL, me) || g.is(id::IN_AIR, me) || g.is(n::IN_WATER, me) {
            return "Fique parado no chão primeiro";
        }
        match g.0.call(n::HUMAN, &me) {
            None => return "Esta versão do jogo não tem essa função",
            Some(r) if r[0] & 0xFF == 0 => return "Só gente faz animações",
            _ => {}
        }
        g.on(id::STOP_TASKS, me, &[1, 0]);
        if !g.on(PLAY, me, &[u64::from(hash), u64::from(-1i32 as u32), 1, 0, f(-1.0), 0]) {
            return "Esta versão do jogo não tem essa função";
        }
        self.last = Some(hash);
        (self.ped, self.time, self.look_at, self.seen) = (me, 0.0, 0.5, false);
        "Animação começando; ande para parar"
    }

    pub fn again(&mut self, g: &Game, me: Entity) -> &'static str {
        match self.last {
            Some(hash) => self.play(g, me, hash),
            None => "Escolha uma animação primeiro",
        }
    }

    pub fn stop(&mut self, g: &Game, me: Entity) -> &'static str {
        if !self.on() {
            return "Nenhuma animação para parar";
        }
        if self.ped == me {
            g.on(id::STOP_TASKS, me, &[1, 0]);
        }
        self.lost();
        "Animação parada"
    }

    /// `walked`: a pessoa mexeu para andar desde o último quadro.
    pub fn tick(&mut self, g: &Game, me: Entity, dt: f32, walked: bool) -> Option<String> {
        if !self.on() {
            return None;
        }
        self.time += dt.clamp(0.0, 0.1);
        // Outro corpo, ou já sentando num carro: a cena acabou sozinha.
        if self.ped != me || g.vehicle(me) != NONE {
            self.lost();
            return None;
        }
        if walked && self.time > GRACE {
            self.stop(g, me);
            return None;
        }
        if self.time < self.look_at {
            return None;
        }
        self.look_at = self.time + 0.5;
        if g.yes(PLAYING, &[me[0], me[1], 0]) {
            self.seen = true;
        } else if self.seen {
            self.lost();
        } else if self.time > START {
            self.stop(g, me);
            return Some("O jogo não fez esta com quem você é agora".into());
        }
        None
    }

    pub fn lost(&mut self) {
        self.ped = NONE;
    }
}

pub static SCENES: &[Group] = &[
    Group { name: "Dançar", help: "Hip hop, latina, rock, eletrônica.", en: ["Dance", "Hip hop, Latin, rock, electronic."], scenes: &[
        s(0x2D4B_22B4, "Hip hop", "Hip hop dance", For::All),
        s(0xA922_7024, "Hip hop animado", "Lively hip hop", For::All),
        s(0x77B9_DB1C, "Latina leve", "Light Latin dance", For::All),
        s(0x562C_B17D, "Latina", "Latin dance", For::All),
        s(0x6BDD_E801, "Rock", "Rock dance", For::All),
        s(0x7801_796B, "Rock animado", "Lively rock", For::All),
        s(0x2FA1_F412, "Rock no máximo", "All-out rock", For::All),
        s(0x7785_B0CE, "Eletrônica", "Electronic dance", For::All),
        s(0xAF92_DD46, "Eletrônica animada", "Lively electronic", For::All),
        s(0xFC24_3571, "Eletrônica no máximo", "All-out electronic", For::All),
        s(0xC3ED_327F, "Mãos para cima", "Hands up", For::All),
        s(0x4567_35B1, "Mãos para cima no máximo", "All-out hands up", For::All),
        s(0x9237_2543, "Dança sem jeito", "Awkward dance", For::Men),
        s(0xEC6D_DEF7, "Hip hop sem jeito", "Awkward hip hop", For::Men),
    ] },
    Group { name: "Fotos e poses", help: "Selfie, braços cruzados, comemorar.", en: ["Photos and poses", "Selfie, arms crossed, celebrating."], scenes: &[
        s(0x966B_6182, "Selfie", "Selfie", For::All),
        s(0x4902_EAC8, "Selfie no espelho", "Mirror selfie", For::All),
        s(0xF735_6024, "Filmar com o celular", "Film with the phone", For::All),
        s(0x8DCC_66AD, "Filmar por cima", "Film from above", For::All),
        s(0x7A36_875A, "Tirar foto", "Take a photo", For::Men),
        s(0x03F4_C5C7, "Braços cruzados", "Arms crossed", For::All),
        s(0x7973_21EB, "De guarda", "On guard", For::All),
        s(0xC5B2_C76A, "Encostar na parede", "Lean on a wall", For::All),
        s(0x739E_C644, "Comemorar", "Celebrate", For::All),
        s(0xE6B7_7638, "Pose de rua", "Street pose", For::All),
        s(0x9DFF_1839, "Olhar de binóculo", "Use binoculars", For::Men),
        s(0xE7FE_060B, "Olhar o mapa", "Read a map", For::All),
    ] },
    Group { name: "Sentar e deitar", help: "No chão, no meio-fio, tomar sol, dormir.", en: ["Sit and lie down", "On the ground, on the curb, sunbathing, sleeping."], scenes: &[
        s(0xA1D7_7BBF, "Sentar no chão", "Sit on the ground", For::All),
        s(0x49A7_A885, "Meditar", "Meditate", For::All),
        s(0x407C_522C, "Ler no chão", "Read on the ground", For::All),
        s(0x780C_425A, "Sentar no meio-fio", "Sit on the curb", For::All),
        s(0xC036_4B35, "Sentar no degrau", "Sit on a step", For::All),
        s(0x928D_0B65, "Sentar encostado", "Sit against a wall", For::All),
        s(0x14B8_208E, "Sentado no celular", "Sit with the phone", For::All),
        s(0xC244_946D, "Deitar de costas", "Lie on your back", For::All),
        s(0x6F79_7360, "Deitar de lado", "Lie on your side", For::All),
        s(0xB884_3E57, "Tomar sol", "Sunbathe", For::All),
        s(0xCCB8_0502, "Dormir no chão", "Sleep on the ground", For::All),
        s(0x9074_D356, "Deitado no celular", "Lie with the phone", For::All),
        s(0x4F17_FABC, "Deitado no notebook", "Lie with the laptop", For::All),
    ] },
    Group { name: "Trabalhar", help: "Varrer, soldar, cozinhar. Quase tudo só com homens.", en: ["Work", "Sweep, weld, cook. Mostly for men only."], scenes: &[
        s(0xD127_77CE, "Varrer", "Sweep", For::Men),
        s(0x2BAB_131E, "Passar pano", "Mop", For::Men),
        s(0x91CD_DBB7, "Soprar folhas", "Blow leaves", For::Men),
        s(0x37B1_4947, "Passar o rastelo", "Rake", For::Men),
        s(0x9315_BEAD, "Martelar", "Hammer", For::Men),
        s(0x4EDF_0519, "Usar a furadeira", "Drill", For::Men),
        s(0xE416_6A86, "Soldar", "Weld", For::Men),
        s(0x435A_0DA1, "Limpar janela", "Clean a window", For::Men),
        s(0xF71F_5EFF, "Lavar com mangueira", "Hose down", For::Men),
        s(0x16A3_A5B3, "Cortar legumes", "Chop vegetables", For::Men),
        s(0x04D8_A3AB, "Segurar placa de obra", "Hold a road sign", For::Men),
        s(0x3460_9DAC, "Anotar na prancheta", "Write on a clipboard", For::All),
        s(0xA178_4D18, "Inspecionar", "Inspect", For::All),
    ] },
    Group { name: "Exercícios", help: "Abdominal, ioga, rosca, alongamento.", en: ["Exercise", "Sit-ups, yoga, curls, stretching."], scenes: &[
        s(0x30CF_8238, "Abdominal", "Sit-ups", For::All),
        s(0xEF7C_9ECA, "Ioga", "Yoga", For::All),
        s(0x281E_9F1E, "Burpee", "Burpees", For::Men),
        s(0xF468_EA13, "Rosca direta", "Bicep curls", For::Men),
        s(0x71B2_E70E, "Elevação lateral", "Lateral raises", For::Men),
        s(0xD9FB_3C93, "Alongar os braços", "Stretch your arms", For::Men),
        s(0x6559_1ABB, "Alongar", "Stretch", For::Women),
    ] },
    Group { name: "Dia a dia", help: "Beber, fumar, comer, pescar, esperar.", en: ["Everyday", "Drink, smoke, eat, fish, wait."], scenes: &[
        s(0x68AA_60CB, "Beber", "Drink", For::All),
        s(0x53C5_566F, "Fumar", "Smoke", For::All),
        s(0xA399_EA23, "Comer sanduíche", "Eat a sandwich", For::All),
        s(0x924F_0761, "Mexer no celular", "Use the phone", For::All),
        s(0x4525_2D74, "Ler revista", "Read a magazine", For::All),
        s(0x2780_0188, "Esperar", "Wait around", For::All),
        s(0x9BD4_50A8, "Pescar", "Fish", For::Men),
        s(0xF37E_3366, "Bater bola de basquete", "Dribble a basketball", For::Men),
    ] },
    Group { name: "Engraçadas", help: "Desmaiar, passar mal, chorar no meio-fio.", en: ["Funny", "Pass out, feel sick, cry on the curb."], scenes: &[
        s(0x3F43_F172, "Beber até tontear", "Drink until dizzy", For::All),
        s(0x25AB_A0AF, "Desmaiar", "Pass out", For::All),
        s(0x8875_5249, "Chorar no meio-fio", "Cry on the curb", For::All),
        s(0x151C_CB19, "Surtar de estresse", "Stress out", For::All),
        s(0xCEAE_E720, "Passar mal", "Feel sick", For::All),
        s(0xCFC2_0DF1, "Sem fôlego", "Out of breath", For::All),
        s(0x49C6_7393, "Espiar pela janela", "Peek through a window", For::Men),
    ] },
];
