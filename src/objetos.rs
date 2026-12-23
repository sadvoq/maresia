//! Objetos criados pelo menu: aparecem na sua frente, seguem você até serem soltos e podem ser
//! apagados. Um Spooner bem enxuto, a partir de `spooner.cpp` do Kerosene (MIT), de onde vêm também
//! os nomes dos modelos (`data/objects.txt`).

use std::f32::consts::{PI, TAU};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use pengvin_mod::input::{
    PAD_A, PAD_B, PAD_DPAD_DOWN, PAD_DPAD_LEFT, PAD_DPAD_RIGHT, PAD_DPAD_UP, PAD_LEFT_SHOULDER, PAD_RIGHT_SHOULDER,
};

use crate::criar::{Maker, Order, erase, show};
use crate::game::{Entity, Game, NONE, Out, f, id, model_key, vector};

pub const MOST: usize = 120;
/// O contêiner serve de rampa e de pista do looping.
pub(crate) const PLATE: &str = "prop_am_container_01a";
const SLOPE: f32 = 18.0 * PI / 180.0;
/// Placas do looping e o raio dele, em metros.
pub const PLATES: usize = 48;
const RADIUS: f32 = 13.0;
const LOOP_AWAY: f32 = 45.0;
const TURN: f32 = 1.6;
const SLIDE: f32 = 6.0;
const LIFT: f32 = 1.5;
const FAR: (f32, f32) = (1.0, 45.0);

pub const KINDS: [&str; 6] = ["Obras e barreiras", "Fogo e acampamento", "Festa e palco", "Praia e lazer", "Casa e rua", "Coisas estranhas"];

/// Tipo, nome e modelo.
pub const OBJECTS: [(usize, &str, &str); 66] = [
    (0, "Rampa de andaime", "sb_23_sj152_scaffolding_ramp"),
    (0, "Contêiner", "prop_am_container_01a"),
    (0, "Contêiner tanque", "prop_am_container_tank_01a"),
    (0, "Andaime", "prop_am_scaffold_01a"),
    (0, "Barreira de concreto", "prop_am_barrier_concrete_01a"),
    (0, "Barreira de plástico", "prop_am_barrier_plastic_01a"),
    (0, "Grade de metal", "prop_am_barrier_metal_01a"),
    (0, "Barreira de corrida", "prop_am_racing_barrier_01a"),
    (0, "Cone", "prop_am_roadcone_01a"),
    (0, "Tambor de trânsito", "prop_am_trafficdrum_01a"),
    (0, "Saco de areia", "prop_am_sandbag_01b"),
    (0, "Pilha de pneus", "prop_am_rub_tyre_pile_01a"),
    (0, "Caixa de madeira", "prop_am_crate_wood_01a"),
    (0, "Barril", "prop_am_barrel_metal_01a"),
    (1, "Fogueira de praia", "prop_am_beach_fire_03a"),
    (1, "Tambor com fogo", "prop_am_barrel_brazier_01a"),
    (1, "Lareira de jardim", "prop_am_firepit_03a"),
    (1, "Tocha", "prop_am_torch_tiki_01a"),
    (1, "Barraca", "prop_am_camping_tent_l_01b"),
    (1, "Churrasqueira", "prop_am_bbq_01a"),
    (1, "Lenha", "prop_am_firewood_pile_01a"),
    (1, "Barril explosivo", "prop_am_barrel_exp_01a"),
    (2, "Caixa de som", "prop_am_speaker_stage_01a"),
    (2, "Mesa de DJ", "prop_am_dj_desk_01a"),
    (2, "Luz de DJ", "prop_am_dj_light_01a"),
    (2, "Luz de palco", "prop_am_light_stage_01a"),
    (2, "Refletor de palco", "prop_am_stage_light_02a"),
    (2, "Bateria", "prop_am_drum_kit_01a"),
    (2, "Amplificador", "prop_am_guitar_amp_02a"),
    (2, "Microfone", "prop_am_microphone_stand_01a"),
    (2, "Arco de balões", "prop_am_balloon_display_arch_01a"),
    (2, "Tenda", "prop_am_gazebo_01a"),
    (2, "Mesa de sinuca", "prop_am_pool_table_01a"),
    (2, "Pingue-pongue", "prop_am_table_tennis_01a"),
    (3, "Flamingo inflável", "prop_am_inflatable_flamingo_01a"),
    (3, "Jacaré inflável", "prop_am_inflatable_alligator_01a"),
    (3, "Tartaruga inflável", "prop_am_inflatable_turtle_01a"),
    (3, "Guarda-sol", "prop_am_parasol_beach_01a"),
    (3, "Cadeira de salva-vidas", "prop_am_chair_lifeguard_01a"),
    (3, "Barco a remo", "prop_am_boat_row_03a"),
    (3, "Piscina de plástico", "prop_am_paddlingpool_02a"),
    (3, "Cesta de basquete", "prop_am_basketball_hoop_01d"),
    (3, "Gol pequeno", "prop_am_soccer_goal_mini_01a"),
    (3, "Bola de futebol", "prop_am_soccerball_01a"),
    (4, "Sofá", "prop_am_sofa_01a_3s"),
    (4, "Banco de praça", "prop_am_bench_01a"),
    (4, "Mesa de piquenique", "prop_am_table_picnic_01a"),
    (4, "Cama", "prop_am_bed_queen_01a"),
    (4, "Máquina de refrigerante", "prop_am_vending_soda_01a"),
    (4, "Caixa eletrônico", "prop_am_atm_generic_01a"),
    (4, "Orelhão", "prop_am_phonebox_01a"),
    (4, "Caçamba", "prop_am_dumpster_01a"),
    (4, "Ponto de ônibus", "prop_am_busstop_02a"),
    (4, "Poste de luz", "prop_am_streetlight_01a"),
    (4, "Mastro", "prop_am_flagpole_01a"),
    (4, "Bandeira do Brasil", "prop_am_flag_nation_brazil_01a"),
    (4, "Banheiro químico", "prop_am_toilet_portable_01a"),
    (5, "Meteorito alienígena", "prop_am_collect_meteorite_alien_01a"),
    (5, "Escultura", "prop_am_art_sculpture_01a"),
    (5, "Outdoor inflável", "prop_am_inflatable_billboard_01a"),
    (5, "Manequim", "prop_am_mannequin_01a"),
    (5, "Jacaré de madeira", "prop_am_wooden_alligator_01a"),
    (5, "Salsicha inflável", "prop_am_inflatable_weiner_01a"),
    (5, "Cocô de vaca", "prop_am_shit_cow_01a"),
    (5, "Torre de guindaste", "prop_am_crane_tower_section_01a"),
    (5, "Pneus no palete", "prop_am_pallet_tyres_01a"),
];

const BUTTONS: [u32; 8] = [
    PAD_DPAD_LEFT, PAD_DPAD_RIGHT, PAD_DPAD_UP, PAD_DPAD_DOWN, PAD_RIGHT_SHOULDER, PAD_LEFT_SHOULDER, PAD_A, PAD_B,
];

/// Os botões que valem enquanto você segura um objeto, vindos do controle (1) e do teclado (0).
#[derive(Default)]
pub struct Hand {
    on: AtomicBool,
    held: [AtomicU32; 2],
    pressed: AtomicU32,
}

impl Hand {
    pub fn on(&self) -> bool {
        self.on.load(Ordering::Acquire)
    }
    /// Devolve o que o jogo não deve ver.
    pub fn press(&self, source: usize, buttons: u32) -> u32 {
        let ours = buttons & BUTTONS.iter().fold(0, |all, b| all | b);
        if !self.on() {
            // O botão que soltou o objeto só chega ao jogo no próximo aperto.
            return self.held[source].fetch_and(buttons, Ordering::Relaxed) & ours;
        }
        let was = self.held[source].swap(ours, Ordering::Relaxed);
        self.pressed.fetch_or(ours & !was & (PAD_A | PAD_B), Ordering::Relaxed);
        ours
    }
    /// Uma tecla que faz o papel de um botão.
    pub fn key(&self, bit: u32, down: bool) {
        let was = self.held[0].load(Ordering::Relaxed);
        self.press(0, if down { was | bit } else { was & !bit });
    }
    fn axis(&self, up: u32, down: u32) -> f32 {
        let held = self.held.iter().fold(0, |all, h| all | h.load(Ordering::Relaxed));
        f32::from(u8::from(held & up != 0)) - f32::from(u8::from(held & down != 0))
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Size {
    pub(crate) lo: [f32; 3],
    hi: [f32; 3],
}

impl Size {
    pub(crate) fn of(g: &Game, key: u64) -> Option<Self> {
        let (mut lo, mut hi) = (Out::new(), Out::new());
        g.run(id::MODEL_SIZE, &[key, lo.ptr(), hi.ptr()]);
        let read = |o: &Out| [o.0[0] as u32, (o.0[0] >> 32) as u32, o.0[1] as u32].map(f32::from_bits);
        let (lo, hi) = (read(&lo), read(&hi));
        let ok = (0..3).all(|i| lo[i].is_finite() && hi[i].is_finite() && hi[i] > lo[i] && hi[i] - lo[i] < 60.0);
        ok.then_some(Self { lo, hi })
    }
    fn half(&self) -> f32 {
        (0..2).map(|i| self.lo[i].abs().max(self.hi[i].abs())).fold(0.5, f32::max)
    }
    /// O lado comprido é o y do modelo?
    fn long_y(&self) -> bool {
        self.hi[1] - self.lo[1] >= self.hi[0] - self.lo[0]
    }
}

/// Posição e giro (inclinar, rolar, virar) de uma rampa que sobe na direção `heading`, com a beirada
/// de baixo rente ao chão.
pub(crate) fn ramp(size: &Size, base: [f32; 3], heading: f32) -> ([f32; 3], [f32; 3]) {
    let axis = usize::from(size.long_y());
    let sunk = size.lo[axis] * SLOPE.sin() + size.hi[2] * SLOPE.cos();
    let at = [base[0], base[1], base[2] - sunk + 0.02];
    let turn = if axis == 1 { [SLOPE, 0.0, heading] } else { [0.0, -SLOPE, heading + PI / 2.0] };
    (at, turn)
}

/// As placas do looping: um círculo que anda de lado o bastante para a saída ficar ao lado da entrada.
/// `base` é o chão onde ele começa.
fn plates(size: &Size, base: [f32; 3], heading: f32) -> Vec<([f32; 3], [f32; 3])> {
    let long_y = size.long_y();
    let wide = if long_y { size.hi[1] - size.lo[1] } else { size.hi[0] - size.lo[0] };
    let (ahead, right) = ([-heading.sin(), heading.cos()], [heading.cos(), heading.sin()]);
    (0..=PLATES)
        .map(|i| {
            let share = i as f32 / PLATES as f32;
            let a = share * TAU;
            // A face de cima encosta no círculo por fora.
            let r = RADIUS + size.hi[2];
            let (along, side) = (a.sin() * r, share * (wide + 0.5));
            let at = [
                base[0] + ahead[0] * along + right[0] * side,
                base[1] + ahead[1] * along + right[1] * side,
                base[2] + RADIUS - a.cos() * r + 0.02,
            ];
            let a = if a > PI { a - TAU } else { a };
            (at, if long_y { [0.0, -a, heading + PI / 2.0] } else { [a, 0.0, heading] })
        })
        .collect()
}

struct Thing {
    e: Entity,
    group: usize,
}

struct Held {
    e: Entity,
    size: Size,
    ramp: bool,
    loose: bool,
    away: f32,
    turn: f32,
    lift: f32,
}

#[derive(Clone, Copy)]
enum Job {
    One { ramp: bool },
    Loop,
}

#[derive(Default)]
pub struct Objects {
    pub hand: Arc<Hand>,
    maker: Maker,
    job: Option<(Job, Size)>,
    /// Onde vai cada placa do looping em andamento.
    track: Vec<([f32; 3], [f32; 3])>,
    held: Option<Held>,
    made: Vec<Thing>,
    group: usize,
    lost: bool,
}

impl Objects {
    fn full(&self, more: usize) -> bool {
        self.made.len() + more > MOST
    }

    fn begin(&mut self, g: &Game, key: u64, job: Job, count: usize) -> Result<Size, String> {
        if self.maker.waiting() > 0 {
            return Err("Ainda estou criando o outro".into());
        }
        // Um carregamento leva os objetos embora: eles não contam mais no limite.
        self.made.retain(|t| g.exists(t.e));
        if self.full(count) {
            return Err(format!("São no máximo {MOST} objetos: apague alguns antes"));
        }
        let Some(size) = Size::of(g, key) else { return Err("Não consegui medir este objeto".into()) };
        self.drop_it(g);
        self.group += 1;
        self.job = Some((job, size));
        Ok(size)
    }

    pub fn object(&mut self, g: &Game, me: Entity, which: usize, loose: bool) -> String {
        let (_, name, model) = OBJECTS[which];
        self.one(g, me, model, name, loose, false)
    }

    pub fn ramp(&mut self, g: &Game, me: Entity) -> String {
        self.one(g, me, PLATE, "Rampa", false, true)
    }

    fn one(&mut self, g: &Game, me: Entity, model: &str, name: &str, loose: bool, ramp: bool) -> String {
        let key = model_key(model);
        let Some((at, heading)) = g.coords(me).zip(g.float(id::HEADING, &me)) else {
            return "Personagem indisponível agora".into();
        };
        if let Err(why) = self.begin(g, key, Job::One { ramp }, 1) {
            return why;
        }
        self.maker.push(Order { key, ped: false, at, heading, loose, tag: 0 });
        format!("Criando {name}...")
    }

    pub fn looping(&mut self, g: &Game, me: Entity) -> String {
        let key = model_key(PLATE);
        let Some(([x, y, z], heading)) = g.coords(me).zip(g.float(id::HEADING, &me)) else {
            return "Personagem indisponível agora".into();
        };
        let size = match self.begin(g, key, Job::Loop, PLATES + 1) {
            Ok(size) => size,
            Err(why) => return why,
        };
        let (x, y) = (x - heading.sin() * LOOP_AWAY, y + heading.cos() * LOOP_AWAY);
        let ground = g.ground_z(x, y, z + 3.0).filter(|gz| (gz + 1.0 - z).abs() < 4.0);
        let Some(ground) = ground else {
            self.job = None;
            return "Preciso de um lugar plano à sua frente".into();
        };
        self.track = plates(&size, [x, y, ground], heading);
        for (tag, (at, _)) in self.track.iter().enumerate() {
            self.maker.push(Order { key, ped: false, at: *at, heading, loose: false, tag });
        }
        "Montando o looping...".into()
    }

    /// Solta o que está na sua mão.
    pub fn drop_it(&mut self, g: &Game) -> bool {
        self.hand.on.store(false, Ordering::Release);
        let Some(h) = self.held.take().filter(|h| g.exists(h.e)) else { return false };
        g.on(id::COLLISION, h.e, &[1, 1, 0]);
        if h.loose {
            // Nesta ordem o objeto acorda e cai; sem isso ele fica parado no ar.
            g.on(id::FREEZE, h.e, &[0]);
            g.on(id::LOAD_COLLISION, h.e, &[1]);
            g.on(id::DYNAMIC, h.e, &[1]);
            g.on(id::HAS_GRAVITY, h.e, &[1]);
            g.on(id::WAKE, h.e, &[]);
            let v = vector([0.0, 0.0, -0.5]);
            g.on(id::SET_VELOCITY, h.e, &v);
        }
        true
    }

    pub fn put_down(&mut self, g: &Game) -> String {
        if self.drop_it(g) { "Objeto no lugar" } else { "Você não está segurando nada" }.into()
    }

    /// Apaga o último, ou o looping inteiro.
    pub fn undo(&mut self, g: &Game) -> String {
        self.hand.on.store(false, Ordering::Release);
        self.held = None;
        if self.maker.waiting() > 0 {
            self.maker.cancel();
            self.job = None;
            if self.made.iter().all(|t| t.group != self.group) {
                // Nem tinha nascido: o objeto de antes fica.
                return "Apagado".into();
            }
        }
        self.made.retain(|t| g.exists(t.e));
        let Some(group) = self.made.last().map(|t| t.group) else { return "Nada para apagar".into() };
        self.made.retain(|t| t.group != group || !erase(g, t.e));
        "Apagado".into()
    }

    pub fn clear(&mut self, g: &Game) -> String {
        let waiting = self.maker.waiting() > 0;
        self.maker.cancel();
        (self.job, self.held) = (None, None);
        self.hand.on.store(false, Ordering::Release);
        let gone = self.made.drain(..).filter(|t| erase(g, t.e)).count();
        if gone == 0 && !waiting { "Nada para apagar" } else { "Tudo apagado" }.into()
    }

    pub fn lost(&mut self) {
        self.maker.cancel();
        self.job = None;
        self.hand.on.store(false, Ordering::Release);
        self.lost = self.held.is_some();
    }

    /// Roda em toda chamada da thread de script.
    pub fn make_tick(&mut self, g: &Game, me: Entity) -> Option<String> {
        let (order, made) = self.maker.tick(g)?;
        let Some((job, size)) = self.job else {
            if let Ok(e) = made {
                erase(g, e);
            }
            return None;
        };
        let e = match made {
            Ok(e) => e,
            Err(why) => {
                self.maker.cancel();
                self.job = None;
                return Some(why.into());
            }
        };
        show(g, e);
        g.on(id::FREEZE, e, &[1]);
        self.made.push(Thing { e, group: self.group });
        match job {
            Job::One { ramp } => {
                self.job = None;
                g.on(id::COLLISION, e, &[0, 0, 0]);
                let room = if g.vehicle(me) == NONE { 1.5 } else if ramp { 15.0 } else { 5.0 };
                let away = (size.half() + room).min(FAR.1);
                self.held = Some(Held { e, size, ramp, loose: order.loose, away, turn: 0.0, lift: 0.0 });
                self.hand.pressed.store(0, Ordering::Relaxed);
                self.hand.on.store(true, Ordering::Release);
                Some("Feche o menu: setinhas giram e aproximam, A solta, B apaga".into())
            }
            Job::Loop => {
                if let Some(&(at, turn)) = self.track.get(order.tag) {
                    put(g, e, at, turn);
                }
                g.on(id::COLLISION, e, &[1, 1, 0]);
                if self.maker.waiting() > 0 {
                    return None;
                }
                self.job = None;
                Some("Looping pronto: entre reto, a uns 100 km/h".into())
            }
        }
    }

    pub fn tick(&mut self, g: &Game, me: Entity, dt: f32) -> Option<String> {
        if std::mem::take(&mut self.lost) {
            // O carregamento interrompeu: o que estava na mão sai.
            if let Some(h) = self.held.take() {
                erase(g, h.e);
                self.made.retain(|t| t.e != h.e);
            }
            return None;
        }
        let h = self.held.as_mut()?;
        if !g.exists(h.e) {
            self.held = None;
            self.hand.on.store(false, Ordering::Release);
            return None;
        }
        let pressed = self.hand.pressed.swap(0, Ordering::Relaxed);
        if pressed & PAD_A != 0 {
            return Some(self.put_down(g));
        }
        if pressed & PAD_B != 0 {
            return Some(self.undo(g));
        }
        let dt = dt.clamp(0.0, 0.1);
        h.turn += self.hand.axis(PAD_DPAD_LEFT, PAD_DPAD_RIGHT) * TURN * dt;
        h.away = (h.away + self.hand.axis(PAD_DPAD_UP, PAD_DPAD_DOWN) * SLIDE * dt).clamp(FAR.0, FAR.1);
        h.lift = (h.lift + self.hand.axis(PAD_RIGHT_SHOULDER, PAD_LEFT_SHOULDER) * LIFT * dt).clamp(-5.0, 20.0);
        let ([x, y, z], heading) = g.coords(me).zip(g.float(id::HEADING, &me))?;
        let (x, y) = (x - heading.sin() * h.away, y + heading.cos() * h.away);
        let ground = g.ground_z(x, y, z + 3.0).filter(|gz| (gz + 1.0 - z).abs() < 6.0).unwrap_or(z - 1.0);
        let base = [x, y, ground + h.lift];
        let (at, turn) = if h.ramp {
            ramp(&h.size, base, heading + h.turn)
        } else {
            ([x, y, base[2] - h.size.lo[2]], [0.0, 0.0, heading + PI + h.turn])
        };
        put(g, h.e, at, turn);
        None
    }
}

pub(crate) fn put(g: &Game, e: Entity, at: [f32; 3], turn: [f32; 3]) {
    let (at, turn) = (vector(at), vector(turn));
    g.on(id::PLACE, e, &[at[0], at[1], 0, 0, 0, f(-1.0)]);
    g.on(id::SET_ROTATION, e, &[turn[0], turn[1], 2, 1]);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Rz(virar)·Rx(inclinar)·Ry(rolar), a ordem 2 do jogo.
    fn world(at: [f32; 3], t: [f32; 3], p: [f32; 3]) -> [f32; 3] {
        let (sr, cr) = t[1].sin_cos();
        let p = [p[0] * cr + p[2] * sr, p[1], -p[0] * sr + p[2] * cr];
        let (sp, cp) = t[0].sin_cos();
        let p = [p[0], p[1] * cp - p[2] * sp, p[1] * sp + p[2] * cp];
        let (sy, cy) = t[2].sin_cos();
        [at[0] + p[0] * cy - p[1] * sy, at[1] + p[0] * sy + p[1] * cy, at[2] + p[2]]
    }
    fn sizes() -> [Size; 2] {
        [
            Size { lo: [-1.2, -6.1, 0.0], hi: [1.2, 6.1, 2.6] },
            Size { lo: [-6.1, -1.2, -1.3], hi: [6.1, 1.2, 1.3] },
        ]
    }

    #[test]
    fn the_ramp_starts_at_the_ground_and_climbs_away() {
        for s in sizes() {
            let h = 0.7f32;
            let (at, t) = ramp(&s, [5.0, 6.0, 3.0], h);
            let end = |k: f32| if s.long_y() { [0.0, 6.1 * k, s.hi[2]] } else { [6.1 * k, 0.0, s.hi[2]] };
            let (low, high) = (world(at, t, end(-1.0)), world(at, t, end(1.0)));
            assert!((low[2] - 3.02).abs() < 0.01, "{low:?}");
            assert!((high[2] - 3.02 - 12.2 * SLOPE.sin()).abs() < 0.01);
            let along = (high[0] - low[0]) * -h.sin() + (high[1] - low[1]) * h.cos();
            assert!(along > 11.0, "{along}");
        }
    }

    #[test]
    fn the_loop_is_closed_smooth_and_leaves_beside_the_entrance() {
        for s in sizes() {
            let h = -0.4f32;
            let track = plates(&s, [0.0, 0.0, 10.0], h);
            let face: Vec<_> = track.iter().map(|&(at, t)| world(at, t, [0.0, 0.0, s.hi[2]])).collect();
            assert!((face[0][2] - 10.02).abs() < 0.01 && (face[PLATES][2] - 10.02).abs() < 0.01);
            assert!((face[PLATES / 2][2] - 10.02 - 2.0 * RADIUS).abs() < 0.01);
            for w in face.windows(2) {
                // Cada placa cobre o vão até a próxima.
                let (dz, flat) = (w[1][2] - w[0][2], (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]));
                assert!(dz.hypot(flat) < 2.0);
            }
            // A face de cima olha sempre para o centro do círculo.
            for (i, &(at, t)) in track.iter().enumerate() {
                let up = world([0.0; 3], t, [0.0, 0.0, 1.0]);
                let a = i as f32 / PLATES as f32 * TAU;
                assert!((up[2] - a.cos()).abs() < 0.01, "{i}: {up:?} {at:?}");
                let ahead = up[0] * -h.sin() + up[1] * h.cos();
                assert!((ahead + a.sin()).abs() < 0.01);
            }
            let side = (face[PLATES][0] - face[0][0]) * h.cos() + (face[PLATES][1] - face[0][1]) * h.sin();
            assert!((side - 12.7).abs() < 0.05, "{side}");
        }
    }
}
