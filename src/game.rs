//! Chamadas ao jogo (GTA VI 1.0.2.1). Os números e a ordem dos argumentos vêm do Cheat Menu do
//! PengVIn e do Kerosene; veja CREDITOS.md.

pub type Entity = [u64; 2];
pub const NONE: Entity = [0, 0];

/// Se uma falha dentro de uma função interna do jogo é segurada. No Windows não é: lá ninguém as chama.
pub static GUARDED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// A única versão do jogo cujos endereços internos conhecemos.
pub const BUILD: u32 = 1_794_606_036;

pub mod id {
    pub const PLAYER_PED: u64 = 0x6471_F11F_F69D_8A77;
    pub const PLAYER_INDEX: u64 = 0x26A8_372B_B81C_7A4F;
    pub const COORDS: u64 = 0x6C66_0BB2_5792_A0F9;
    pub const PLACE: u64 = 0x53E2_5C7A_DC65_CCAE;
    pub const FREEZE: u64 = 0x294E_68AB_8261_0485;
    pub const HEADING: u64 = 0x91D0_AAF8_3DCF_226A;
    pub const ROTATION: u64 = 0x3CD3_4B70_1F63_5079;
    pub const SET_ROTATION: u64 = 0x0121_BBE1_6337_CEB2;
    pub const EXISTS: u64 = 0xD1F0_E988_2BD4_2914;
    pub const IS_PED: u64 = 0xD225_B15A_307E_896E;
    pub const IS_PLAYER: u64 = 0x7393_4974_EDAC_B3CB;
    pub const VEHICLE: u64 = 0xE5D1_5782_9F6B_52FE;
    pub const ON_FOOT: u64 = 0x4C80_A64D_FE01_1982;
    pub const IN_AIR: u64 = 0xB68D_FF49_7791_C813;
    pub const JUMPING: u64 = 0xFF5F_4068_3125_43A6;
    pub const INVINCIBLE: u64 = 0x3BD9_0347_5A3C_78C9;
    pub const CAN_BE_DAMAGED: u64 = 0x46F1_79E0_F2F9_2ADD;
    pub const VISIBLE: u64 = 0x37B2_7ED0_E86B_4B03;
    pub const CAN_RAGDOLL: u64 = 0xA95A_B1D5_4ED7_C88F;
    pub const STAMINA: u64 = 0x7640_5DE0_98A9_7F2F;
    pub const MAX_HEALTH: u64 = 0x92E8_F3C3_EA28_A89F;
    pub const SET_HEALTH: u64 = 0x7420_54EA_53D8_9812;
    pub const IGNORE_ALL: u64 = 0x76DA_47AD_CB9C_F589;
    pub const IGNORE_POLICE: u64 = 0x3CDC_5451_252F_7504;
    pub const MAX_WANTED: u64 = 0x11DC_91E6_D75B_42D3;
    pub const CLEAR_WANTED: u64 = 0x6D73_8559_B1B4_6693;
    pub const RAISE_WANTED: u64 = 0x88C9_7E5E_37D8_2C5F;
    pub const RANDOM_COPS: u64 = 0xFDB2_AC92_EFD1_974D;
    pub const VELOCITY: u64 = 0x95BE_623A_0D24_F67E;
    pub const SET_VELOCITY: u64 = 0x9169_2E90_E366_4484;
    pub const FORCE: u64 = 0xCCC0_F63B_0EA1_70A2;
    pub const FORCE_CENTRE: u64 = 0xACCB_24C8_CE25_8313;
    pub const EXPLOSION: u64 = 0x6256_DACF_8290_A709;
    pub const NEARBY_PEDS: u64 = 0x8173_B594_DC07_0A03;
    pub const NEARBY_CARS: u64 = 0x05DE_F27D_3007_9634;

    pub const WEAPON_IN_HAND: u64 = 0x465F_E2AB_C578_1BB4;
    pub const HOLD_WEAPON: u64 = 0xAB68_83F3_5209_6D4D;
    pub const CARRYING: u64 = 0x2BD7_4AAD_0D65_E791;
    pub const AMMO_TYPE: u64 = 0xCD94_608B_8015_2C74;
    pub const MAX_AMMO: u64 = 0x85DF_36CC_23E9_EDD3;
    pub const SET_AMMO: u64 = 0xEE18_9281_A02E_1E0F;
    pub const REFILL_CLIP: u64 = 0x543F_AA0B_F5D5_4848;
    pub const INFINITE_CLIP: u64 = 0x4943_58BE_0455_E1F9;
    pub const SHOOTING: u64 = 0x32F8_0E5E_CB9E_97D7;
    pub const GIVE_ITEM: u64 = 0xF6B9_0B9A_3B4F_8493;
    pub const CAM_COORD: u64 = 0xF467_A691_A6AC_DFDF;
    pub const CAM_ROTATION: u64 = 0xA7D6_A859_FDAD_2D4A;
    pub const CAM_PLACE: u64 = 0x611B_6219_0611_82BE;
    pub const CAM_LOOK: u64 = 0xE3C5_BF3D_6B74_C6CB;
    pub const CAM_FOV: u64 = 0x7726_2BD6_D899_91A6;
    pub const CAM_ACTIVE: u64 = 0x9EC7_FF37_78D6_A435;
    pub const CAM_DESTROY: u64 = 0x2802_AEBA_B198_1F49;
    pub const RENDER_CAMS: u64 = 0x1B6B_D1B0_CCD7_EE98;
    pub const MODEL_SIZE: u64 = 0x2FAB_5818_2347_222A;
    pub const RAY: u64 = 0x5CE1_AA79_C886_F927;
    pub const RAY_RESULT: u64 = 0xAEF7_04E2_1217_5383;

    pub const FIX: u64 = 0x562E_51A9_867E_ED7D;
    pub const ENGINE_HEALTH: u64 = 0x74B9_AB10_7423_A466;
    pub const BODY_HEALTH: u64 = 0x0D73_985F_AA33_551B;
    pub const TANK_HEALTH: u64 = 0x1C41_36B3_954D_6E71;
    pub const DIRT: u64 = 0x116E_A2F5_8A73_CB9F;
    pub const TYRES_BURST: u64 = 0xCAEF_901A_142F_5B16;
    pub const VISIBLE_DAMAGE: u64 = 0x17EE_ABE3_B407_ECE5;
    pub const CAN_BREAK: u64 = 0x4B9B_99EE_3A12_62A6;
    pub const MIN_FUEL: u64 = 0x6B5A_E56C_DDA2_D72A;
    pub const POWER: u64 = 0xAD41_E5E7_3182_066B;
    pub const TOP_SPEED: u64 = 0x8B35_3295_CA52_6C73;
    pub const FORWARD_SPEED: u64 = 0x60ED_0918_0606_D50B;
    pub const SPEED: u64 = 0x5ACC_207E_0494_5AEF;

    pub const TELEPORT: u64 = 0xA122_59A4_2077_DD3A;
    pub const TELEPORT_ACTIVE: u64 = 0x787C_014A_F7A1_1514;
    pub const TELEPORT_STOP: u64 = 0xB99F_E417_F7A7_479E;
    pub const REQUEST_COLLISION: u64 = 0x9D5F_CC36_F5C8_DF0E;
    pub const COLLISION_LOADED: u64 = 0xAD46_30A3_414E_9FF6;
    pub const GROUND_Z: u64 = 0x9CE6_1954_D5D6_3565;
    pub const WATER_Z: u64 = 0x5D9D_3FC0_230C_96F5;
    pub const WAYPOINT_ACTIVE: u64 = 0x3954_A11B_DFD4_E440;
    pub const WAYPOINT: u64 = 0x3C08_78C4_D64C_F2F8;

    pub const VITAL_MAX: u64 = 0x9B2B_5774_6024_69A3;
    pub const SET_VITAL: u64 = 0xC335_7AF4_A6E5_DEC9;
    pub const ARMOUR_PROFILE: u64 = 0x3A50_3835_85BB_93AA;
    pub const HEALTH: u64 = 0x158C_3F08_7DC9_7878;
    pub const SET_MAX_HEALTH: u64 = 0x7A68_274A_E991_8309;
    pub const DEAD: u64 = 0x18AF_B445_82A4_E077;
    pub const FOCUS_ON: u64 = 0xA062_B76B_2193_7A68;
    pub const FOCUS_CHARGE: u64 = 0x8C63_A232_9E25_363C;
    pub const STARS_SCORE: u64 = 0xEA51_341D_1592_1F32;
    pub const NO_COLLISION: u64 = 0xB7EC_78A5_1FA7_F137;
    pub const HAS_GRAVITY: u64 = 0x5EF7_C058_F312_48D7;
    pub const SET_SPIN: u64 = 0x6C02_4422_F1CA_C1EA;

    pub const IS_VEHICLE: u64 = 0xA033_13B3_3C26_950B;
    pub const MODEL: u64 = 0x6DEF_2C9A_2589_560C;
    pub const MODEL_IS_BOAT: u64 = 0xA48B_C4EA_8663_0383;
    pub const LAST_VEHICLE: u64 = 0xF4F4_E615_D069_188D;
    pub const CAR_GRAVITY: u64 = 0x588A_DBCC_60B3_3179;
    pub const CAR_LOCK: u64 = 0xF8A2_AA26_6908_7595;
    pub const CAR_IMMOBILE: [u64; 2] = [0xE0EF_4FFB_6A7C_23C7, 0xEF71_85CF_3B34_C7C6];
    pub const CAR_ENGINE: u64 = 0x3465_D187_49B3_05EB;
    pub const CAR_EXPLODE: u64 = 0x13A8_9628_8A23_1261;
    pub const GET_ENGINE_HEALTH: u64 = 0xBC4D_DF7E_6F24_0053;
    pub const GET_BODY_HEALTH: u64 = 0x81CC_3E91_BDEE_C47A;
    pub const PART_SLOT: u64 = 0x5F92_5840_40AF_FA8B;
    pub const PART_FIT: u64 = 0xF8D9_720A_B963_3C40;
    pub const PART_REMOVE: u64 = 0xBAF4_5734_DD93_7C4E;
    pub const PARTS_ON: u64 = 0xA94B_764B_C661_FD57;
    pub const PRESETS_OF: u64 = 0xC16C_62D9_131B_10A7;
    pub const PRESET_APPLY: u64 = 0x6641_A3E9_5C5A_9BCF;
    pub const ITEM_SLOT: u64 = 0xAC7E_989C_A030_3B7A;
    pub const PAINT_RGB: u64 = 0xCC96_74C5_3671_0C5C;
    pub const HAS_NITRO: u64 = 0xCAC4_3A3D_F623_52DD;
    pub const NITRO_LEVEL: u64 = 0xF860_8BD9_6BB7_A1E7;
    pub const NITRO_SIZE: u64 = 0x2004_0CD6_E831_8D64;
    pub const DRIVE: u64 = 0x62CC_82FF_B7FE_BD6A;
    pub const DRIVE_SPEED: u64 = 0x82CE_26F7_A364_7B42;
    pub const DRIVE_STYLE: u64 = 0x8277_5098_2531_E41C;
    pub const STOP_TASKS: u64 = 0xE950_0D32_1E10_C3ED;

    pub const LOAD_MODEL: u64 = 0x9DB9_03CF_05D7_01C5;
    pub const MODEL_LOADED: u64 = 0x622A_2E49_ED7C_4747;
    pub const FREE_MODEL: u64 = 0xD742_B065_B526_9106;
    pub const CREATE_PED: u64 = 0x84FA_C91E_D5FE_7B56;
    pub const KEEP: u64 = 0xF7D1_A791_23E6_3D77;
    pub const DELETE_PED: u64 = 0x066C_9A3A_33F1_0EBF;
    pub const DELETE_CAR: u64 = 0x73B5_8F07_1DF5_6F62;
    pub const LAW: u64 = 0x0E8B_D0B8_7E65_22A1;
    pub const SIDE: u64 = 0x9D26_A0FB_8242_2FB7;
    pub const SET_SIDE: u64 = 0x7D62_226D_37F5_8B53;
    pub const SET_HOME_SIDE: u64 = 0xAE78_6617_524C_0DF9;
    pub const HURT_BY_SIDE: u64 = 0x79B6_1FEA_F10E_504E;
    pub const GROUP: u64 = 0x4B18_598A_0E9D_1ECC;
    pub const JOIN_GROUP: u64 = 0x9A24_CE4A_60CB_7F01;
    pub const CALM: u64 = 0x9268_240B_6075_56B2;
    pub const ACCURACY: u64 = 0xE2B6_2149_8510_47A3;
    pub const COMBAT_FLAG: u64 = 0xF86A_1FE6_6088_6B8C;
    pub const LOADOUT: u64 = 0x338D_A2FB_7665_FB50;
    pub const FIGHT: u64 = 0xF845_3B7B_0E99_1B7B;
    pub const FIGHTING: u64 = 0x9959_D871_B7A6_0E03;
    pub const FOLLOW: u64 = 0xCA84_7381_CFB5_1BD1;
    pub const SEAT_FREE: u64 = 0x355B_131B_1FAD_3E4E;
    pub const PUT_IN_CAR: u64 = 0x61E3_F9C2_08A4_F29D;
    pub const LEAVE_CAR: u64 = 0xC090_DDB8_AFB2_AB20;
    pub const ALL_FLEE: u64 = 0xD0E2_14F5_2A3E_6759;
    pub const SET_ON_FIRE: u64 = 0x5BB2_97DD_3B23_8BE7;
    pub const STOP_FIRES: u64 = 0x42BD_E8F7_24C7_0DB8;
    pub const SHAKE_CAM: u64 = 0xAFAD_FAD6_264C_E4B9;

    pub const CLEAR_AREA: u64 = 0x1588_2A4E_C477_D569;
    pub const WIND: u64 = 0x23FB_5660_2FF3_D27D;
    pub const FREE_WEATHER: [u64; 2] = [0xECE1_B516_27A2_01A3, 0x9001_C33C_7F5C_670E];
    pub const LIGHTNING: u64 = 0xAEF0_5F7F_C962_4A4D;
    pub const REVEAL: u64 = 0xA991_3491_8CCB_7BFD;
    pub const REVEAL_DONE: u64 = 0x0815_AC2C_9CD5_5EF4;
    pub const SAVE: u64 = 0xC558_FB94_2845_F764;
    pub const HOURS: u64 = 0x3D4E_6E66_37D3_0DF7;
    pub const MINUTES: u64 = 0x47DC_2440_B1E9_DDCE;

    pub const SET_CLOCK: u64 = 0x04D2_1127_C5AD_3A60;
    pub const PAUSE_CLOCK: u64 = 0x6D40_C881_B2E5_A6F3;
    pub const WEATHER: u64 = 0x01F6_A4A5_A6E8_B0E5;
    pub const TIME_SCALE: u64 = 0xAF7A_B7A9_697D_509F;
    pub const GRAVITY: u64 = 0x469B_4D71_49A5_CD26;
    pub const OPEN_DOOR: u64 = 0x5B98_DBED_AAF3_1C6D;
    pub const SHUT_DOOR: u64 = 0xE02F_15F6_95C3_DB46;
    pub const SHUT_DOORS: u64 = 0xA4EE_0DA5_5B00_329B;
    pub const DOOR_IS_OPEN: u64 = 0xC385_6EF8_851E_6EEB;
    pub const UPRIGHT: u64 = 0xAE9F_3C41_A9C6_7419;
    pub const IN_SEAT: u64 = 0x8F49_AC99_44BF_22DD;
    pub const GAME_TIMER: u64 = 0x582C_0998_B098_1713;
    pub const IN_WATER: u64 = 0x53BB_98DC_221A_3EDA;
    pub const DYNAMIC: u64 = 0x0993_1CBB_0403_BB8C;
    pub const COLLISION: u64 = 0xF6BA_C473_0990_7DF6;
    pub const CREATE_CAR: u64 = 0xE964_9529_58DE_F7B3;
    pub const RAGDOLL: u64 = 0xA7E3_A4AA_B81B_1688;
    pub const IN_MELEE: u64 = 0xE152_AEA6_B1DF_64D3;
    pub const MELEE_TARGET: u64 = 0xED68_02C6_E75C_1611;
    pub const HURT_BY: u64 = 0xEEBC_5379_8491_8413;
    pub const FORGET_HURT: u64 = 0xB231_02F0_44E6_5382;
    pub const INVENTORY_OF: u64 = 0x5C09_919C_EC2D_CB5D;
    pub const STORY_WHO: u64 = 0xE14D_40F7_F7B2_B95D;
    pub const ITEM_FIND: u64 = 0xE7A3_7576_7792_02C1;
    pub const ITEM_RECORD: u64 = 0x3B54_6F76_68FF_1710;
    pub const ITEM_CHILD: u64 = 0xD4C7_C4BB_3265_B7A0;
    pub const ITEM_EQUIP: u64 = 0x7AD8_9F2F_8CBC_EE1D;
    pub const TANK_SAFE: [u64; 2] = [0x5DFF_E3EB_A86A_0418, 0xE64F_B500_48F6_7954];
    /// Pedestres, pedestres parados, carros, carros soltos, carros estacionados: por quadro.
    pub const DENSITY: [u64; 5] = [
        0x20E1_0293_D13A_DD21,
        0x5E3F_C767_85AA_9EBC,
        0x03D8_4ECC_9F9C_8B14,
        0x6F1E_15F3_E06E_2BBB,
        0xC729_E2B5_0120_5689,
    ];

    // Bagunça, direção e desafios.
    pub const WAKE: u64 = 0x0F1D_F8CF_8EFC_EE52;
    pub const STOP_NOW: u64 = 0x834C_DF67_555C_B075;
    pub const PASS_THROUGH: u64 = 0x7DDC_3C72_1FC8_40F9;
    pub const SCRIPT_FIRE: u64 = 0xFBAF_C777_947C_9E81;
    pub const BURNING: u64 = 0x31DA_83C1_E428_3C8E;
    pub const PUT_OUT: u64 = 0x3BF3_E167_7C6F_8AE2;
    pub const FISTS: u64 = 0x12D1_91DE_F700_EF66;
    pub const WANTED: u64 = 0xF674_0262_543A_CD06;
    pub const NITRO_ON: u64 = 0x6A3A_984C_13B3_B0E7;
    pub const FX_READY: u64 = 0x6EC7_0A29_9A44_8D0D;
    pub const FX_LOAD: u64 = 0x43F2_B170_0D4D_CAC4;
    pub const FX_USE: u64 = 0x3DCB_22ED_5EF2_4F80;
    /// Efeito contínuo num ponto. Sem nome na tabela do jogo; o Kerosene conferiu no jogo.
    pub const FX_AT: u64 = 0x98DF_1D7A_C33C_D18C;
    pub const FX_MOVE: u64 = 0x36B0_17C4_2C5B_56A0;
    pub const FX_STOP: u64 = 0xF774_ECC4_DD68_F0C5;
    pub const FX_REMOVE: u64 = 0x8636_76D6_BA6A_670A;
    pub const CAM_ROT: u64 = 0xF528_78E6_9C20_597E;
    pub const FOCUS_AT: u64 = 0x99BA_BF1D_DA09_1077;
    pub const FOCUS_CLEAR: u64 = 0x1B6C_1041_7933_5083;
    pub const HUD_ON: u64 = 0xE517_4438_7071_BD00;
    pub const CREATE_OBJECT: u64 = 0xB5D9_3148_0F97_5EE7;
    pub const MODEL_VALID: u64 = 0xF848_F103_C6D3_7271;
    pub const DELETE_ANY: u64 = 0x42E6_5B68_B32C_7387;
    pub const LOAD_COLLISION: u64 = 0x12B7_F8D1_6461_1CE5;
    pub const WANDER: u64 = 0xD8B0_95E4_4463_1F88;
    pub const STAND: u64 = 0x126C_E6A6_6E64_1EC1;
    pub const CLOCK_RATE: u64 = 0x9AFE_13AD_1B34_72ED;
    pub const SET_CLOCK_RATE: u64 = 0xB725_3097_FB11_24C7;
    pub const HOLD_WEATHER: u64 = 0x247E_EB50_28B5_3208;
    pub const FAR_LIGHTS: u64 = 0x953D_8116_32D7_B1D0;
    pub const SEA: u64 = 0x077E_C096_03F2_1411;
    pub const NEXT_WEATHER: u64 = 0x09D5_557C_AEFD_E2C9;

    // Quem está com a câmera e com o jogador: só leem.
    pub const GAME_CAM: u64 = 0xB7CB_1BED_799F_158E;
    pub const FADED_OUT: u64 = 0x20D0_07B8_0AB8_D37F;
    pub const FADING_OUT: u64 = 0x1847_72FF_FD0C_6410;
    /// Sem nome na tabela do jogo; o villain-wear, do PengVIn, usa como "cena tocando".
    pub const CUTSCENE: u64 = 0x5729_0336_25ED_A6F2;
    pub const FREE_AIM: u64 = 0xB41E_3162_6C90_6982;
    pub const ARRESTED: u64 = 0x9C3A_7C8B_37E7_C516;
    /// Transparência, de 0 a 255. O voo do Kerosene e a vitrine do VISE usam no jogo.
    pub const ALPHA: u64 = 0xE261_8458_F208_96D4;
    /// Ponto, ponteiro do nó, ponteiro do ângulo, 1, 3.0 e falso: como o Kerosene chama no jogo.
    pub const NEAR_ROAD: u64 = 0x34DB_CCAB_DC30_02B3;
    /// Dirigir até um ponto, pela rua.
    pub const DRIVE_THERE: u64 = 0x9A62_8858_1D5D_55D0;
}

/// O que o motor usa do jogo; nos testes, um jogo de mentira.
pub trait Api {
    /// `None` quando esta versão do jogo não tem a função. Só na thread de script.
    fn call(&self, hash: u64, args: &[u64]) -> Option<[u64; 2]>;
    fn read(&self, addr: u64, out: &mut [u8]) -> bool;
    fn build(&self) -> u32;
    fn script_thread(&self) -> u64;
    fn tls_block(&self) -> u64;
    /// Chama uma função interna do jogo pelo deslocamento na imagem.
    fn call_internal(&self, offset: u64, args: &[u64]) -> bool;
    /// Como `call_internal`, com a resposta da função; `None` se ela falhou.
    fn internal(&self, _offset: u64, _args: &[u64]) -> Option<u64> {
        None
    }
    fn spawn_vehicle(&self, payload: &str) -> bool;
    fn image_base(&self) -> u64;
    /// Põe (ou tira, se negativo) dinheiro na carteira: quanto tinha e quanto ficou.
    fn wallet(&self, amount: i64) -> Result<(i64, i64), &'static str>;
    /// Deposita no banco: quanto o banco aceitou.
    fn bank(&self, amount: i64) -> Result<i64, &'static str>;
    fn story(&self, ask: crate::story::Ask) -> String;
    /// Multiplica a velocidade a pé; 1 é o normal. Falso se o jogo não aceitou.
    fn run_speed(&self, times: f32) -> bool;
    /// Uma câmera nova, ainda desligada.
    fn camera(&self) -> Option<u32>;
    /// Pede o meio do próximo quadro do jogo; `take_frame` entrega depois.
    fn ask_frame(&self, seq: u32, share: f32);
    fn take_frame(&self, seq: u32) -> Option<crate::estudio::Frame>;
    fn log(&self, text: &str);
    /// Tira o espalhar e o recuo da arma, e devolve o que estiver desligado. Falso se não dá.
    fn steady(&self, _weapon: u32, _spread: bool, _recoil: bool) -> bool {
        false
    }
    /// Quem oferece lugar para uma peça de arma neste encaixe, e quantas cabem em cada um.
    fn part_homes(&self, _part: u32, _slot: u32) -> Vec<(Entity, i64)> {
        Vec::new()
    }
    /// Pede ao jogo para guardar uma peça no encaixe do dono; ela aparece um pouco depois.
    fn book_part(&self, _inventory: u32, _part: u32, _slot: u32, _owner: Entity) -> bool {
        false
    }
    /// Uma busca interna do jogo pelo deslocamento na imagem: só lê e devolve um endereço, ou zero.
    fn lookup(&self, _offset: u64, _args: &[u64]) -> u64 {
        0
    }
}

pub fn f(v: f32) -> u64 {
    u64::from(v.to_bits())
}

pub fn vector(v: [f32; 3]) -> [u64; 2] {
    [f(v[0]) | (f(v[1]) << 32), f(v[2])]
}

fn unvector(r: [u64; 2]) -> [f32; 3] {
    [
        f32::from_bits(r[0] as u32),
        f32::from_bits((r[0] >> 32) as u32),
        f32::from_bits(r[1] as u32),
    ]
}

pub fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    a.iter().zip(b).map(|(a, b)| (a - b) * (a - b)).sum::<f32>().sqrt()
}

pub const fn joaat(name: &str) -> u32 {
    let name = name.as_bytes();
    let (mut h, mut i) = (0u32, 0);
    while i < name.len() {
        h = h.wrapping_add(name[i].to_ascii_lowercase() as u32);
        h = h.wrapping_add(h << 10);
        h ^= h >> 6;
        i += 1;
    }
    h = h.wrapping_add(h << 3);
    h ^= h >> 11;
    h.wrapping_add(h << 15)
}

/// Espaço de saída alinhado, como o jogo espera.
#[repr(C, align(16))]
pub struct Out(pub [u64; 8]);

impl Out {
    pub fn new() -> Self {
        Self([0; 8])
    }
    pub fn ptr(&mut self) -> u64 {
        self.0.as_mut_ptr() as u64
    }
}

pub struct Game<'a>(pub &'a dyn Api);

impl Game<'_> {
    pub fn run(&self, hash: u64, args: &[u64]) -> bool {
        self.0.call(hash, args).is_some()
    }

    pub fn yes(&self, hash: u64, args: &[u64]) -> bool {
        self.0.call(hash, args).is_some_and(|r| r[0] & 0xFF != 0)
    }

    /// Chama com a entidade na frente dos outros argumentos.
    pub fn on(&self, hash: u64, e: Entity, rest: &[u64]) -> bool {
        // Na pilha: isto roda dezenas de vezes por quadro.
        let mut all = [0u64; 16];
        let n = 2 + rest.len();
        if n > all.len() {
            return self.run(hash, &[&e[..], rest].concat());
        }
        all[..2].copy_from_slice(&e);
        all[2..n].copy_from_slice(rest);
        self.run(hash, &all[..n])
    }

    pub fn is(&self, hash: u64, e: Entity) -> bool {
        self.yes(hash, &e)
    }

    pub fn vec(&self, hash: u64, args: &[u64]) -> Option<[f32; 3]> {
        self.0
            .call(hash, args)
            .map(unvector)
            .filter(|v| v.iter().all(|c| c.is_finite()))
    }

    pub fn float(&self, hash: u64, args: &[u64]) -> Option<f32> {
        self.0
            .call(hash, args)
            .map(|r| f32::from_bits(r[0] as u32))
            .filter(|v| v.is_finite())
    }

    pub fn player(&self) -> Entity {
        self.0.call(id::PLAYER_PED, &[]).unwrap_or(NONE)
    }

    pub fn vehicle(&self, ped: Entity) -> Entity {
        self.0.call(id::VEHICLE, &[ped[0], ped[1], 0]).unwrap_or(NONE)
    }

    pub fn exists(&self, e: Entity) -> bool {
        e != NONE && self.is(id::EXISTS, e)
    }

    pub fn coords(&self, e: Entity) -> Option<[f32; 3]> {
        self.vec(id::COORDS, &[e[0], e[1], 1])
    }

    pub fn place(&self, e: Entity, at: [f32; 3]) {
        let v = vector(at);
        self.on(id::PLACE, e, &[v[0], v[1], 0, 0, 0, 0]);
    }

    pub fn protect(&self, e: Entity, on: bool) {
        self.on(id::INVINCIBLE, e, &[u64::from(on)]);
        self.on(id::CAN_BE_DAMAGED, e, &[u64::from(!on)]);
    }

    pub fn ground_z(&self, x: f32, y: f32, from: f32) -> Option<f32> {
        let (mut z, mut normal) = (Out::new(), Out::new());
        let v = vector([x, y, from]);
        let found = self.yes(id::GROUND_Z, &[v[0], v[1], z.ptr(), normal.ptr()]);
        let z = f32::from_bits(z.0[0] as u32);
        (found && z.is_finite()).then_some(z)
    }

    pub fn water_z(&self, x: f32, y: f32) -> Option<f32> {
        // Mar (perto de zero) e lagos mais altos.
        [2.0f32, 25.0, 100.0, 500.0]
            .into_iter()
            .filter_map(|from| {
                let mut out = Out::new();
                let v = vector([x, y, from]);
                let found = self.yes(id::WATER_Z, &[v[0], v[1], out.ptr()]);
                let z = f32::from_bits(out.0[0] as u32);
                (found && z.is_finite() && z > -500.0).then_some(z)
            })
            .reduce(f32::max)
    }

    pub fn explode(&self, at: [f32; 3], size: f32, shake: f32) {
        let v = vector(at);
        self.run(id::EXPLOSION, &[v[0], v[1], 0, f(size), 1, 0, f(shake)]);
    }

    /// Empurrão no mundo, com os argumentos que o Kerosene testou no jogo.
    pub fn push(&self, e: Entity, force: [f32; 3]) {
        let v = vector(force);
        self.on(id::FORCE, e, &[1, v[0], v[1], 0, 0, 0, 0, 1, 1, 0, 1]);
    }

    /// Tira do mundo; nunca o jogador.
    pub fn delete(&self, e: Entity) -> bool {
        if e == self.player() || !self.exists(e) {
            return false;
        }
        self.on(id::KEEP, e, &[1, 1]);
        let mut out = Out::new();
        out.0[..2].copy_from_slice(&e);
        let native = if self.is(id::IS_PED, e) { id::DELETE_PED } else { id::DELETE_CAR };
        self.run(native, &[out.ptr()]) && !self.exists(e)
    }

    /// Leva a velocidade para perto de `to`, sem tranco.
    pub fn steer(&self, e: Entity, to: [f32; 3], most: f32) {
        let now = self.vec(id::VELOCITY, &[e[0], e[1], 0]).unwrap_or([0.0; 3]);
        let d = [0, 1, 2].map(|i| to[i] - now[i]);
        let len = distance(d, [0.0; 3]);
        let k = if len > most { most / len } else { 1.0 };
        self.push(e, d.map(|c| c * k));
    }

    /// Pessoas e veículos em volta (sem você e sem o seu veículo), com posição e distância.
    pub fn around(&self, me: Entity, radius: f32) -> Vec<(Entity, [f32; 3], f32)> {
        let Some(centre) = self.coords(me) else { return Vec::new() };
        let mine = self.vehicle(me);
        let mut found: Vec<(Entity, [f32; 3], f32)> = Vec::new();
        for (native, extra) in [(id::NEARBY_PEDS, true), (id::NEARBY_CARS, false)] {
            let mut out = Out::new();
            let args = [me[0], me[1], out.ptr(), u64::from(u32::MAX)];
            if !self.run(native, if extra { &args } else { &args[..3] }) {
                continue;
            }
            for e in self.managed_list(out.0[0]) {
                if e == me || e == mine || found.iter().any(|o| o.0 == e) || !self.exists(e) {
                    continue;
                }
                if extra && (!self.is(id::IS_PED, e) || self.is(id::IS_PLAYER, e)) {
                    continue;
                }
                let Some(at) = self.coords(e) else { continue };
                let d = distance(at, centre);
                if d <= radius {
                    found.push((e, at, d));
                }
            }
        }
        found
    }

    pub fn read_u64(&self, addr: u64) -> Option<u64> {
        let mut b = [0; 8];
        self.0.read(addr, &mut b).then(|| u64::from_le_bytes(b))
    }

    pub fn read_u32(&self, addr: u64) -> Option<u32> {
        let mut b = [0; 4];
        self.0.read(addr, &mut b).then(|| u32::from_le_bytes(b))
    }

    /// Lista interna do jogo: quantidade em +0x10, entidades de 16 bytes a partir de +0x28.
    fn managed_list(&self, list: u64) -> Vec<Entity> {
        let Some(count) = (list != 0).then(|| self.read_u64(list + 0x10)).flatten() else {
            return Vec::new();
        };
        if count == 0 || count > 512 {
            return Vec::new();
        }
        let mut raw = vec![0u8; count as usize * 16];
        if !self.0.read(list + 0x28, &mut raw) {
            return Vec::new();
        }
        let word = |b: &[u8]| u64::from_le_bytes(b.try_into().unwrap_or_default());
        raw.chunks_exact(16)
            .map(|c| [word(&c[..8]), word(&c[8..])])
            .filter(|e| *e != NONE)
            .collect()
    }
}

/// O número de 64 bits que o jogo usa para um modelo: a metade do MurmurHash3 x64 128 do nome.
pub fn model_key(name: &str) -> u64 {
    const C1: u64 = 0x87c3_7b91_1142_53d5;
    const C2: u64 = 0x4cf5_ad43_2745_937f;
    let mix1 = |k: u64| k.wrapping_mul(C1).rotate_left(31).wrapping_mul(C2);
    let mix2 = |k: u64| k.wrapping_mul(C2).rotate_left(33).wrapping_mul(C1);
    let end = |mut k: u64| {
        k = (k ^ (k >> 33)).wrapping_mul(0xff51_afd7_ed55_8ccd);
        k = (k ^ (k >> 33)).wrapping_mul(0xc4ce_b9fe_1a85_ec53);
        k ^ (k >> 33)
    };
    let name = name.to_ascii_lowercase();
    let half = |b: &[u8]| {
        b.iter().enumerate().fold(0u64, |k, (i, &b)| k | (u64::from(b) << (8 * i)))
    };
    let (mut h1, mut h2) = (0u64, 0u64);
    let blocks = name.as_bytes().chunks_exact(16);
    let tail = blocks.remainder();
    for b in blocks {
        h1 = (h1 ^ mix1(half(&b[..8]))).rotate_left(27).wrapping_add(h2);
        h1 = h1.wrapping_mul(5).wrapping_add(0x52dc_e729);
        h2 = (h2 ^ mix2(half(&b[8..]))).rotate_left(31).wrapping_add(h1);
        h2 = h2.wrapping_mul(5).wrapping_add(0x3849_5ab5);
    }
    if tail.len() > 8 {
        h2 ^= mix2(half(&tail[8..]));
    }
    if !tail.is_empty() {
        h1 ^= mix1(half(&tail[..tail.len().min(8)]));
    }
    let len = name.len() as u64;
    h1 ^= len;
    h2 ^= len;
    h1 = h1.wrapping_add(h2);
    h2 = h2.wrapping_add(h1);
    end(h1).wrapping_add(end(h2))
}
