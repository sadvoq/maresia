//! O que liga as cenas, a perseguição viva e o desafio do dia ao motor.

use super::*;
use crate::cenas::{Plan, SCENES, Stage};
use crate::minhas_cenas::Moment;
use crate::perseguicao::Held;

impl Engine {
    /// Os pedidos das páginas daqui.
    pub(super) fn scene_run(&mut self, g: &Game, me: Entity, c: Command) -> String {
        match c {
            Command::Scene(i) => match SCENES.get(i) {
                Some(s) => self.play(g, me, Plan::of(s)),
                None => "Esta cena não existe mais".into(),
            },
            Command::SceneUndo => self.undo_scene(g, me),
            Command::MyScene(id) => match self.moments.find(id).map(Moment::plan) {
                Some(plan) => self.play(g, me, plan),
                None => "Esta cena já foi apagada".into(),
            },
            Command::KeepScene => self.keep(g, me),
            Command::ForgetScene(id) => self.moments.forget(g, id),
            Command::DayRun => {
                if self.daily.on() {
                    self.daily.stop();
                    return "Desafio encerrado. Desfazer a cena te leva de volta".into();
                }
                let course = crate::desafio_dia::course(self.day);
                let said = self.play(g, me, course.plan());
                if self.scenes.waiting() {
                    self.daily.expect(self.day);
                }
                said
            }
            Command::DayBest => match self.daily.of(self.day) {
                Some(t) => format!("Melhor tempo de hoje: {}", crate::desafio_dia::clock(t)),
                None => "Ninguém correu hoje ainda".into(),
            },
            Command::DriveSpot(at, name) => self.drive_there(g, me, at, name),
            _ => String::new(),
        }
    }

    fn scene_refuses(&self) -> Option<&'static str> {
        if self.camera.on() {
            return Some("Saia da câmera livre primeiro");
        }
        if self.body.busy() {
            return Some("Espere a mudança de agora acabar");
        }
        if self.race.on() {
            return Some("Pare a corrida primeiro");
        }
        if self.replay.busy() {
            return Some("Espere um pouco e tente de novo");
        }
        (self.studio.on() || self.fly.on() || self.spawning.is_some()).then_some("Fique parado no chão primeiro")
    }

    fn play(&mut self, g: &Game, me: Entity, plan: Plan) -> String {
        if let Some(why) = self.scene_refuses() {
            return why.into();
        }
        if self.teleport.is_some() {
            return "Já estou te levando".into();
        }
        if self.scores.chasing() {
            return "Termine o desafio das 6 estrelas antes".into();
        }
        if g.coords(me).is_none() {
            return "Personagem indisponível agora".into();
        }
        // A cena guarda o tempo de verdade, e não o da perseguição.
        self.alive.stop(g, true);
        self.daily.stop();
        let first = self.scenes.home().is_none();
        let stage = Stage {
            teleport: &mut self.teleport, safe: &mut self.safe, births: &mut self.births, picked: self.picked,
            never: self.toggles[Toggle::NeverWanted as usize], busy: false,
        };
        let said = self.scenes.start(g, me, plan, &stage);
        if let Some(home) = self.scenes.home().filter(|_| first) {
            self.spots.leave(home);
        }
        if self.scenes.waiting() && self.drive.take().is_some() {
            g.on(id::STOP_TASKS, me, &[0, 0]);
        }
        said
    }

    fn undo_scene(&mut self, g: &Game, me: Entity) -> String {
        if let Some(why) = self.scene_refuses() {
            return why.into();
        }
        self.daily.stop();
        self.drive = None;
        let mut stage = Stage {
            teleport: &mut self.teleport, safe: &mut self.safe, births: &mut self.births, picked: self.picked, never: false, busy: false,
        };
        self.scenes.undo(g, me, &mut stage)
    }

    /// "Desligar tudo": nada disto continua, e a pessoa fica onde está.
    pub(super) fn scene_off(&mut self, g: &Game, me: Entity) {
        self.daily.stop();
        self.alive.stop(g, true);
        self.scenes.close(g, me, true);
    }

    fn keep(&mut self, g: &Game, me: Entity) -> String {
        if self.moments.full() {
            return format!("São no máximo {} cenas: apague uma antes", crate::minhas_cenas::MOST);
        }
        let car = g.vehicle(me);
        let what = if car == NONE { me } else { car };
        if g.is(id::IN_AIR, what) || g.is(id::IN_WATER, what) || self.teleport.is_some() || self.fly.on() {
            return "Fique parado no chão primeiro".into();
        }
        let (Some(at), Some(turn), Some(minutes)) = (crate::cenas::stand(g, me, car), g.float(id::HEADING, &what), crate::ceu::minutes(g)) else {
            return "Não consegui ler sua posição".into();
        };
        let key = g.0.call(id::MODEL, &car).filter(|_| car != NONE).map_or(0, |r| r[0]);
        let model = pengvin_mod::vehicles::VEHICLES.iter().find(|v| v.key == key && !v.is_boat() && !v.is_aircraft());
        let saved = model.map(|v| {
            let look = self.parts.rack(g, car).zip(self.parts.on(g, car));
            let (kit, parts) = look.map_or((0, Vec::new()), |(rack, on)| (self.parts.kit(g, rack), pecas::kept(&self.parts, on)));
            Saved { car: v, kit, parts }
        });
        let name: &'static str = Box::leak(crate::lugares::name(g, at).into_boxed_str());
        self.moments.save(g, Moment { at, turn, minutes, weather: crate::ceu::now(g), car: saved, name })
    }

    fn drive_there(&mut self, g: &Game, me: Entity, to: [f32; 3], name: &'static str) -> String {
        let car = g.vehicle(me);
        let model = g.0.call(id::MODEL, &car).map_or(0, |r| r[0]);
        if g.yes(id::MODEL_IS_BOAT, &[model]) || g.is(id::IN_AIR, car) {
            return "O piloto automático é só para carro e moto".into();
        }
        let Some(at) = g.coords(car) else { return "Personagem indisponível agora".into() };
        // A rua mais perto do lugar; longe demais, o próprio ponto.
        let near = |n: &[f32; 3]| (n[0] - to[0]).hypot(n[1] - to[1]) < 120.0;
        let to = [to[2], at[2]].into_iter().filter_map(|z| crate::cenas::road(g, [to[0], to[1], z])).find(near).unwrap_or(to);
        if (to[0] - at[0]).hypot(to[1] - at[1]) < ARRIVED {
            return "Você já está lá".into();
        }
        let style = self.choices[Choice::DriveSpeed as usize];
        g.on(id::CAR_ENGINE, car, &[1, 1, 0]);
        if !drive_to(g, me, car, style, to) {
            return "Esta versão do jogo não tem essa função".into();
        }
        self.drive = Some(Drive { car, to: Some(to), since: Instant::now(), style, there: true });
        self.takeover = false;
        format!("Dirigindo até {name}")
    }

    pub(super) fn scene_tick(&mut self, g: &Game, me: Entity, dt: f32, on: &[bool; TOGGLES], choices: &[usize; CHOICES]) -> Notes {
        let is = |t: Toggle| on[t as usize];
        let mut notes = Notes::new();
        let mut stage = Stage {
            teleport: &mut self.teleport, safe: &mut self.safe, births: &mut self.births, picked: self.picked, never: is(Toggle::NeverWanted), busy: self.body.busy(),
        };
        let built = self.scenes.on();
        notes.extend(self.scenes.tick(g, me, dt, self.ticks, &mut stage));
        if built && !self.scenes.on() {
            // Fechar a cena mexe nas estrelas: isso não é escapar.
            self.getaway.cancel();
        }
        if let Some(picked) = self.scenes.given.take() {
            self.picked = picked;
        }
        let held = Held {
            weather: is(Toggle::HoldWeather),
            clock: is(Toggle::FreezeClock) || choices[Choice::ClockSpeed as usize] != 0,
            wind: choices[Choice::Wind as usize] != 0,
        };
        let alive = is(Toggle::LiveChase) && !self.scenes.on() && !self.studio.on();
        notes.extend(self.alive.tick(g, me, dt, alive, held, self.picked).map(str::to_owned));
        if self.daily.on() {
            let helped = self.teleport.is_some() || self.fly.on() || self.drive.is_some() || self.fouled
                || [Toggle::Cruise, Toggle::Glide, Toggle::WaterDrive, Toggle::Nitro, Toggle::CarFloat, Toggle::CarGod].into_iter().any(is)
                || [Choice::Power, Choice::Speed, Choice::Gravity, Choice::Grip, Choice::Horn, Choice::Brake].into_iter().any(|c| choices[c as usize] != 0);
            let ready = self.scenes.ready(crate::desafio_dia::NAME);
            // Sem opção ligada na largada, montar a cena não conta como ajuda.
            notes.extend(self.daily.tick(g, me, self.ticks, ready, self.scenes.on(), helped));
        }
        self.hud.job = self.scenes.job().or_else(|| self.daily.job());
        notes
    }
}

/// Entrega o volante até um ponto fixo. Os argumentos são os do Auto Drive do Kerosene (MIT), testado no jogo.
pub(super) fn drive_to(g: &Game, me: Entity, car: Entity, style: usize, to: [f32; 3]) -> bool {
    let (speed, rules) = DRIVES[style];
    let at = vector(to);
    let ok = g.on(id::DRIVE_THERE, me, &[car[0], car[1], at[0], at[1], f(speed), 1, 0, rules, f(7.5), f(-1.0)]);
    g.on(id::DRIVE_STYLE, me, &[rules]);
    g.on(id::DRIVE_SPEED, me, &[f(speed)]);
    ok
}
