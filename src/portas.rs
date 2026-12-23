//! Portas, capô, trancas, trazer o último veículo e aderência. As portas são as do menu do ViceHook; a
//! aderência é a conta de `vehhandling` do Kerosene (os dois MIT).

use pengvin_mod::vehicles::{VEHICLES, VehicleCategory};

use crate::game::{Entity, Game, NONE, distance, f, id, vector};
use crate::menu::Command;

const HOOD: u64 = 4;
const TRUNK: u64 = 5;
/// Quanto o carro pesa a mais no chão em alta velocidade.
const GRIPS: [f32; 4] = [1.0, 1.25, 1.5, 2.0];
const MISSING: &str = "Esta versão do jogo não tem essa função";

pub fn doors(g: &Game, car: Entity, c: Command) -> String {
    let said = |ok: bool, text: &str| if ok { text } else { MISSING }.to_owned();
    let flip = |door: u64, open: &str, shut: &str| {
        if g.yes(id::DOOR_IS_OPEN, &[car[0], car[1], door]) {
            said(g.on(id::SHUT_DOOR, car, &[door, 0]), shut)
        } else {
            said(g.on(id::OPEN_DOOR, car, &[door, 0, 0]), open)
        }
    };
    match c {
        Command::OpenDoors => {
            let ok = (0..6).map(|door| g.on(id::OPEN_DOOR, car, &[door, 0, 0])).fold(true, |a, b| a & b);
            said(ok, "Tudo aberto")
        }
        Command::ShutDoors => said(g.on(id::SHUT_DOORS, car, &[0]), "Tudo fechado"),
        Command::Hood => flip(HOOD, "Capô aberto", "Capô fechado"),
        Command::Trunk => flip(TRUNK, "Porta-malas aberto", "Porta-malas fechado"),
        Command::LockCar => said(g.on(id::CAR_LOCK, car, &[2]), "Trancado"),
        _ => said(crate::nascer::unlock(g, car), "Destrancado"),
    }
}

/// O último veículo usado, na sua frente e virado como você.
pub fn bring(g: &Game, me: Entity) -> &'static str {
    let car = g.0.call(id::LAST_VEHICLE, &[]).unwrap_or(NONE);
    if !g.exists(car) || !g.is(id::IS_VEHICLE, car) {
        return "Você ainda não usou um veículo";
    }
    if car == g.vehicle(me) {
        return "Você já está nele";
    }
    let model = g.0.call(id::MODEL, &car).map_or(0, |r| r[0]);
    if g.yes(id::MODEL_IS_BOAT, &[model]) {
        return "Barco não dá para trazer";
    }
    if g.vehicle(me) != NONE {
        return "Saia do veículo antes";
    }
    let (Some([x, y, z]), Some(h)) = (g.coords(me), g.float(id::HEADING, &me)) else {
        return "Personagem indisponível agora";
    };
    let (x, y) = (x - h.sin() * 5.0, y + h.cos() * 5.0);
    let ground = g.ground_z(x, y, z + 2.0).filter(|low| (low - z).abs() < 5.0).unwrap_or(z - 0.9);
    g.on(id::FORWARD_SPEED, car, &[f(0.0), 0]);
    g.place(car, [x, y, ground + 1.0]);
    // A mesma unidade da leitura: o ângulo do personagem no formato da rotação.
    if let Some(turn) = g.vec(id::ROTATION, &[me[0], me[1], 2]) {
        let v = vector([0.0, 0.0, turn[2]]);
        g.on(id::SET_ROTATION, car, &[v[0], v[1], 2, 1]);
    }
    let there = g.coords(car).is_some_and(|at| distance(at, [x, y, ground]) < 8.0);
    if there { "Seu veículo está aqui" } else { "O jogo não trouxe o veículo" }
}

/// Aeronaves e barcos que a lista do jogo põe em outras categorias.
pub const NOT_CARS: [&str; 8] = ["buzzard", "cargobob", "crake", "lazer", "maverick", "polmav", "valkyrie", "coastguard"];

/// Um empurrão para baixo a cada quadro, só com as rodas no chão e o carro de pé.
#[derive(Default)]
pub struct Grip {
    /// O relógio do jogo no último quadro: parado na pausa, não empurra.
    at: Option<u32>,
}

impl Grip {
    pub fn tick(&mut self, g: &Game, me: Entity, level: usize) {
        let extra = GRIPS[level] - 1.0;
        if extra <= 0.0 {
            self.at = None;
            return;
        }
        let Some(now) = g.0.call(id::GAME_TIMER, &[]).map(|r| r[0] as u32) else { return };
        let step = self.at.replace(now).map_or(0, |at| now.wrapping_sub(at));
        let car = g.vehicle(me);
        if !(1..=250).contains(&step) || car == NONE || g.is(id::IN_AIR, car) || g.is(id::IN_WATER, car) {
            return;
        }
        let model = g.0.call(id::MODEL, &car).map_or(0, |r| r[0]);
        let road = VEHICLES.iter().find(|v| v.key == model).is_some_and(|v| {
            !v.is_boat() && !v.is_aircraft() && v.category != VehicleCategory::TrailersTrains && !NOT_CARS.contains(&v.model)
        });
        let driver = g.0.call(id::IN_SEAT, &[car[0], car[1], 0xFFFF_FFFF]) == Some(me);
        let speed = g.float(id::SPEED, &car).unwrap_or(0.0);
        if !road || !driver || speed < 1.0 || !g.float(id::UPRIGHT, &car).is_some_and(|u| u > 0.35) {
            return;
        }
        let (k, dt) = ((speed / 20.0).min(1.0), (step as f32 / 1000.0).min(0.1));
        let v = vector([0.0, 0.0, -extra * 9.81 * k * k * dt]);
        g.on(id::FORCE_CENTRE, car, &[1, v[0], v[1], 0, 1, 1, 0]);
    }
}
