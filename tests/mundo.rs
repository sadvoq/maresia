//! Câmera, gente, objetos e mundo contra o jogo de mentira. Nada daqui prova o jogo real.

mod falso;

use falso::*;
use maresia::camera::{Pose, Sticks, along};
use maresia::engine::take;
use maresia::game::{Game, id};
use maresia::menu::*;
use pengvin_mod::input::{PAD_A, PAD_B, PAD_DPAD_UP, PAD_X, PAD_Y, Pad};

fn f32s(w: &[u64]) -> [f32; 3] {
    [w[0] as u32, (w[0] >> 32) as u32, w[1] as u32].map(f32::from_bits)
}
fn one(v: f32) -> u64 { u64::from(v.to_bits()) }
fn count(r: &Run, native: u64) -> usize { r.api.calls.borrow().iter().filter(|c| c.0 == native).count() }
fn cam_at(r: &Run) -> [f32; 3] { f32s(&r.api.last(id::CAM_PLACE).unwrap()[1..3]) }
fn filming() -> Run {
    let mut r = Run::new();
    r.menu.toggles[Toggle::FreeCam as usize] = true;
    assert!(r.ticks(1)[0].starts_with("Câmera livre"));
    r
}
fn given_back(r: &Run) {
    assert_eq!(r.api.last(id::RENDER_CAMS).unwrap()[0], 0);
    assert_eq!(r.api.last(id::HUD_ON).unwrap(), [1]);
    assert!(count(r, id::FOCUS_CLEAR) > 0);
    assert!(!r.engine.camera.lens.on());
}

#[test]
fn the_camera_flies_and_gives_everything_back() {
    let mut r = filming();
    assert_eq!(r.api.last(id::RENDER_CAMS).unwrap()[0], 1);
    assert_eq!(r.api.last(id::FREEZE).unwrap()[2], 1);
    assert_eq!(r.api.last(id::INVINCIBLE).unwrap()[2], 1);
    let from = cam_at(&r);
    r.engine.camera.lens.steer(1, Sticks { forward: 1.0, up: 0.5, ..Sticks::default() });
    r.ticks(60);
    let to = cam_at(&r);
    assert!(to[1] > from[1] + 5.0 && to[2] > from[2] + 2.0, "{from:?} {to:?}");
    // O mundo carrega em volta dela.
    assert_eq!(f32s(&r.api.last(id::FOCUS_AT).unwrap()), to);
    // Nunca vai longe demais de você.
    r.menu.choices[Choice::CamSpeed as usize] = 2;
    r.ticks(900);
    assert!((cam_at(&r)[1] - 20.0) < 501.0);
    r.menu.toggles[Toggle::FreeCam as usize] = false;
    assert_eq!(r.ticks(1), ["Câmera de volta ao normal"]);
    given_back(&r);
    assert_eq!(r.api.last(id::CAM_DESTROY).unwrap()[0], 9);
    assert_eq!(r.api.last(id::FREEZE).unwrap()[2], 0);
    assert_eq!(r.api.last(id::INVINCIBLE).unwrap()[2], 0);
    r.api.calls.borrow_mut().clear();
    r.ticks(40);
    assert_eq!(count(&r, id::CAM_PLACE) + count(&r, id::HUD_ON) + count(&r, id::FREEZE), 0);
}

#[test]
fn time_slows_only_while_filming() {
    let mut r = filming();
    r.menu.choices[Choice::Speed as usize] = 1;
    r.menu.choices[Choice::CamTime as usize] = maresia::camera::STOPPED;
    r.ticks(2);
    assert_eq!(r.api.last(id::TIME_SCALE).unwrap(), [one(0.01)]);
    r.menu.toggles[Toggle::FreeCam as usize] = false;
    r.ticks(2);
    assert_eq!(r.api.last(id::TIME_SCALE).unwrap(), [one(0.5)]);
    r.menu.all_off();
    r.ticks(2);
    assert_eq!(r.api.last(id::TIME_SCALE).unwrap(), [one(1.0)]);
}

#[test]
fn loading_midway_returns_the_camera_and_does_not_reopen_it() {
    let mut r = filming();
    r.menu.choices[Choice::CamTime as usize] = 3;
    r.ticks(3);
    r.frame += 1;
    let (t, c, q) = take(&mut r.menu);
    r.engine.tick(&Game(&r.api), r.frame, 0.016, false, t, c, q);
    given_back(&r);
    assert_eq!(r.api.last(id::TIME_SCALE).unwrap(), [one(1.0)]);
    assert!(r.engine.camera.take_close());
    r.ticks(80);
    assert_eq!(count(&r, id::CAM_DESTROY), 1);
    assert_eq!(r.api.last(id::FREEZE).unwrap()[2], 0);
    assert_eq!(count(&r, id::CAM_ACTIVE), 2);
    // Desligar e ligar abre de novo.
    r.menu.toggles[Toggle::FreeCam as usize] = false;
    r.ticks(1);
    r.menu.toggles[Toggle::FreeCam as usize] = true;
    r.ticks(1);
    assert!(r.engine.camera.on());
}

#[test]
fn without_the_natives_the_camera_says_so_and_stays_closed() {
    let mut r = Run::new();
    r.api.missing.set(true);
    r.menu.toggles[Toggle::FreeCam as usize] = true;
    assert_eq!(r.ticks(3).len(), 1);
    assert!(!r.engine.camera.on() && r.engine.camera.take_close());
}

#[test]
fn a_reload_in_the_middle_frees_the_camera() {
    let mut r = filming();
    let file = std::env::temp_dir().join(format!("maresia-{}-{:?}", std::process::id(), std::thread::current().id()));
    r.engine = maresia::engine::Engine::new(file, Default::default());
    r.menu.toggles[Toggle::FreeCam as usize] = false;
    r.api.calls.borrow_mut().clear();
    r.ticks(70);
    given_back(&r);
    assert_eq!(r.api.last(id::FREEZE).unwrap()[2], 0);
}

#[test]
fn the_path_goes_through_every_point_without_jumps() {
    let p = |x: f32, y: f32, yaw: f32| Pose { at: [x, y, 5.0], yaw, pitch: 0.0, roll: 0.0, fov: 60.0 };
    // O último trecho passa pela volta do ângulo: tem que ir pelo lado curto.
    let points = [p(0.0, 0.0, 2.9), p(10.0, 0.0, 3.1), p(12.0, 30.0, -3.1)];
    let start = along(&points, 0.0).unwrap();
    assert!(start.at == points[0].at && (start.yaw - 2.9).abs() < 0.001);
    let end = along(&points, 1.0).unwrap();
    assert!((end.at[1] - 30.0).abs() < 0.01 && (end.yaw + 3.1).abs() < 0.01, "{end:?}");
    let steps: Vec<Pose> = (0..=600).map(|i| along(&points, i as f32 / 600.0).unwrap()).collect();
    assert!(steps.iter().any(|s| (s.at[0] - 10.0).hypot(s.at[1]) < 0.2));
    for w in steps.windows(2) {
        assert!((w[1].at[0] - w[0].at[0]).hypot(w[1].at[1] - w[0].at[1]) < 0.25);
        assert!((w[1].yaw.sin() - w[0].yaw.sin()).abs() < 0.02);
    }
    assert_eq!(along(&[], 0.5), None);
    // Dois pontos iguais não dividem por zero.
    assert!(along(&[points[0], points[0]], 0.4).unwrap().at[0].is_finite());
}

#[test]
fn the_pad_marks_plays_stops_time_and_leaves() {
    let mut r = filming();
    let lens = r.engine.camera.lens.clone();
    let press = |r: &mut Run, b: u32| {
        let mut pad = Pad { left_y: 1.0, right_trigger: 1.0, ..Pad::default() };
        lens.pad(&mut r.menu, &mut pad.clone(), 0);
        let mask = lens.pad(&mut r.menu, &mut pad, b);
        assert_eq!((pad.left_y, pad.right_trigger, mask & b), (0.0, 0.0, b));
    };
    press(&mut r, PAD_X);
    assert_eq!(r.ticks(1), ["Marque pelo menos dois pontos"]);
    press(&mut r, PAD_A);
    assert_eq!(r.ticks(30), ["Ponto 1 marcado"]);
    press(&mut r, PAD_A);
    assert_eq!(r.ticks(30), ["Ponto 2 marcado"]);
    let before = cam_at(&r);
    press(&mut r, PAD_X);
    r.ticks(1);
    assert!(cam_at(&r)[1] < before[1], "{:?} {before:?}", cam_at(&r));
    r.ticks(6 * 63);
    press(&mut r, PAD_Y);
    assert_eq!(r.menu.pick(Choice::CamTime), maresia::camera::STOPPED);
    press(&mut r, PAD_Y);
    assert_eq!(r.menu.pick(Choice::CamTime), 0);
    // Com o menu aberto, B é do menu.
    r.menu.open = true;
    press(&mut r, PAD_B);
    assert!(r.menu.on(Toggle::FreeCam));
    r.menu.open = false;
    press(&mut r, PAD_B);
    assert!(!r.menu.on(Toggle::FreeCam));
    r.ticks(1);
    assert_eq!(lens.leftover(PAD_B), PAD_B);
    assert_eq!((lens.leftover(0), lens.leftover(PAD_B)), (0, 0));
}

#[test]
fn orbit_turns_around_the_car_and_teleport_waits() {
    let mut r = Run::new();
    r.api.in_car.set(true);
    assert!(r.ask(Command::CamOrbit, 1).contains(&"Girando em volta".to_owned()));
    r.ticks(100);
    let a = cam_at(&r);
    r.ticks(200);
    let b = cam_at(&r);
    assert!((a[0] - b[0]).hypot(a[1] - b[1]) > 3.0);
    for p in [a, b] {
        assert!(((p[0] - 10.0).hypot(p[1] - 20.0) - 8.0).abs() < 1.0, "{p:?}");
    }
    // No carro ninguém congela.
    assert_eq!(count(&r, id::FREEZE), 0);
    assert_eq!(r.ask(Command::Waypoint, 1), ["Saia da câmera livre primeiro"]);
    assert_eq!(r.ask(Command::CamOrbit, 1), ["Parou de girar"]);
}

/// O jogo aceita os modelos e guarda quem nasceu e quem sumiu.
fn creating() -> Run {
    let r = Run::new();
    r.api.poke(0x20_5000 + 136 * 5 + 0x10, 0x5A67_CA80_1EB4_3EC7);
    let (born, gone) = (std::cell::Cell::new(0u64), std::cell::RefCell::new(Vec::new()));
    *r.api.extra.borrow_mut() = Some(Box::new(move |f, native, args| match native {
        id::MODEL_VALID => Some([1, 0]),
        id::CREATE_PED | id::CREATE_OBJECT => {
            // A tarefa termina na hora, com uma entidade nova.
            born.set(born.get() + 1);
            f.poke(0x30_0010, 5 << 16);
            f.poke(0x30_0028, 0x1000 + born.get());
            f.poke(0x30_0030, if native == id::CREATE_PED { 0xA } else { 0xB });
            Some([0x30_0000, 0])
        }
        id::DELETE_PED | id::DELETE_ANY => {
            gone.borrow_mut().push(unsafe { *(args[0] as *const u64) });
            Some([0, 0])
        }
        id::IS_PED if args[1] == 0xB => Some([0, 0]),
        id::EXISTS if args[0] >= 0x1000 => Some([u64::from(!gone.borrow().contains(&args[0])), 0]),
        _ => None,
    }));
    r
}

#[test]
fn people_are_made_told_what_to_do_and_deleted() {
    for (mood, native) in [(0, id::STAND), (1, id::WANDER), (2, id::FOLLOW), (3, id::FIGHT)] {
        let mut r = creating();
        r.menu.choices[Choice::Mood as usize] = mood;
        r.menu.choices[Choice::Kind as usize] = 9;
        let mut notes = r.ask(Command::Person(true), 1);
        notes.extend(r.ticks(40));
        assert_eq!(notes, ["Criando o grupo...", "Prontos: 5 de 20"]);
        assert_eq!((count(&r, id::CREATE_PED), count(&r, native)), (5, 5));
        // Nascem visíveis e sem função de polícia.
        assert_eq!((count(&r, id::VISIBLE), r.api.last(id::LAW).unwrap()[2]), (5, 0));
        assert_eq!(count(&r, id::LOADOUT), 0);
        assert_eq!(r.ask(Command::PeopleUndo, 1), ["Apagado"]);
        assert_eq!(r.ask(Command::PeopleClear, 1), ["Tudo apagado"]);
        assert_eq!(count(&r, id::DELETE_PED), 5);
        assert_eq!(r.ask(Command::PeopleUndo, 1), ["Nada para apagar"]);
    }
}

#[test]
fn people_have_a_limit_and_loading_forgets_the_queue() {
    let mut r = creating();
    for _ in 0..4 {
        r.ask(Command::Person(true), 1);
    }
    r.ticks(150);
    assert_eq!(count(&r, id::CREATE_PED), 20);
    assert_eq!(r.ask(Command::Animal(0), 1), ["São no máximo 20: apague alguém antes"]);
    r.ask(Command::PeopleClear, 1);
    r.ask(Command::Person(true), 3);
    r.frame += 1;
    let (t, c, q) = take(&mut r.menu);
    r.engine.tick(&Game(&r.api), r.frame, 0.016, false, t, c, q);
    let made = count(&r, id::CREATE_PED);
    r.ticks(100);
    assert!(made < 25);
    assert_eq!(count(&r, id::CREATE_PED), made);
}

#[test]
fn sea_animals_need_water_and_unknown_models_are_refused() {
    let mut r = Run::new();
    let shark = maresia::gente::ANIMALS.iter().position(|a| a.2).unwrap();
    assert_eq!(r.ask(Command::Animal(shark), 1), ["Olhe para a água para criar este animal"]);
    // O jogo de mentira diz que nenhum modelo existe.
    assert!(r.ask(Command::Animal(0), 3).contains(&"O jogo não tem este modelo".to_owned()));
    assert_eq!(count(&r, id::CREATE_PED), 0);
}

#[test]
fn an_object_follows_you_and_is_put_down() {
    for loose in [false, true] {
        let mut r = creating();
        let hand = r.engine.objects.hand.clone();
        r.menu.toggles[Toggle::Loose as usize] = loose;
        r.ticks(1);
        let notes = r.ask(Command::Object(4), 8);
        assert!(notes.last().unwrap().starts_with("Feche o menu"), "{notes:?}");
        assert_eq!(r.api.last(id::CREATE_OBJECT).unwrap()[6], u64::from(loose));
        assert!(hand.on());
        let place = |r: &Run| f32s(&r.api.last(id::PLACE).unwrap()[2..4]);
        let from = place(&r);
        // No chão (7.0), pela parte de baixo do modelo.
        assert!((from[2] - 7.7).abs() < 0.01, "{from:?}");
        assert_eq!(hand.press(1, PAD_DPAD_UP), PAD_DPAD_UP);
        r.ticks(30);
        assert!(place(&r)[1] > from[1] + 2.0);
        hand.press(1, PAD_A);
        assert_eq!(r.ticks(1), ["Objeto no lugar"]);
        assert!(!hand.on());
        assert_eq!(r.api.last(id::COLLISION).unwrap()[2..], [1, 1, 0]);
        assert_eq!((r.api.last(id::FREEZE).unwrap()[2], count(&r, id::WAKE)), (u64::from(!loose), usize::from(loose)));
        // O mesmo aperto não chega ao jogo.
        assert_eq!((hand.press(1, PAD_A), hand.press(1, 0), hand.press(1, PAD_A)), (PAD_A, 0, 0));
        r.api.calls.borrow_mut().clear();
        r.ticks(20);
        assert_eq!(count(&r, id::PLACE), 0);
        assert_eq!(r.ask(Command::ObjectUndo, 1), ["Apagado"]);
        assert_eq!(count(&r, id::DELETE_ANY), 1);
    }
}

#[test]
fn the_loop_is_built_and_deleted_whole() {
    let mut r = creating();
    r.ask(Command::Ramp, 8);
    r.ask(Command::PutDown, 1);
    r.ask(Command::Looping, 1);
    let notes = r.ticks(300);
    assert_eq!(notes, ["Looping pronto: entre reto, a uns 100 km/h"]);
    assert_eq!(count(&r, id::CREATE_OBJECT), 50);
    r.ask(Command::ObjectUndo, 1);
    assert_eq!(count(&r, id::DELETE_ANY), 49);
    r.ask(Command::ObjectClear, 1);
    assert_eq!(count(&r, id::DELETE_ANY), 50);
    // Cancelar no meio não deixa sobra.
    r.ask(Command::Looping, 20);
    r.ask(Command::ObjectClear, 100);
    assert_eq!(count(&r, id::DELETE_ANY), count(&r, id::CREATE_OBJECT));
}

#[test]
fn loading_with_an_object_in_hand_removes_it() {
    let mut r = creating();
    r.ask(Command::Object(0), 8);
    r.frame += 1;
    let (t, c, q) = take(&mut r.menu);
    r.engine.tick(&Game(&r.api), r.frame, 0.016, false, t, c, q);
    assert!(!r.engine.objects.hand.on());
    r.ticks(70);
    assert_eq!(count(&r, id::DELETE_ANY), 1);
    assert_eq!(r.ask(Command::PutDown, 1), ["Você não está segurando nada"]);
}

#[test]
fn places_are_named_kept_and_forgotten() {
    let file = std::env::temp_dir().join(format!("maresia-lugares-{}.txt", std::process::id()));
    // O formato antigo tinha um lugar só, sem nome.
    std::fs::write(&file, "1.5 2.5 3.5\n").unwrap();
    let start = || {
        let mut r = Run::new();
        r.engine = maresia::engine::Engine::new(file.clone(), Default::default());
        r.ticks(80);
        r.engine.display(&mut r.menu);
        r
    };
    let mut r = start();
    let note = r.ask(Command::SaveSpot, 1).remove(0);
    assert!(note.starts_with("Salvo: ") && note.ends_with(", 14:05"), "{note}");
    drop(r);
    let mut r = start();
    let text = std::fs::read_to_string(&file).unwrap();
    assert_eq!(text.lines().count(), 2);
    assert!(text.starts_with("1.5 2.5 3.5|Lugar salvo\n"), "{text}");
    assert_eq!(r.ask(Command::ForgetSpot([1.5, 2.5, 3.5], ""), 1), ["Lugar apagado: Lugar salvo"]);
    assert_eq!(r.ask(Command::ForgetSpot([1.5, 2.5, 3.5], ""), 1), ["Este lugar já foi apagado"]);
    for _ in 0..11 { r.ask(Command::SaveSpot, 1); }
    assert_eq!(r.ask(Command::SaveSpot, 1), ["São no máximo 12 lugares: apague um antes"]);
    std::fs::remove_file(&file).unwrap();
}

#[test]
fn a_teleport_can_be_undone_once() {
    let mut r = Run::new();
    assert_eq!(r.ask(Command::TeleBack, 1), ["Você ainda não usou o teleporte"]);
    let [x, y, _] = r.api.at.get();
    r.ask(Command::Place([300.0, 400.0, 10.0], "lá"), 2000);
    assert_eq!(r.ask(Command::TeleBack, 1), ["Indo: onde você estava"]);
    r.ticks(2000);
    let back = r.api.at.get();
    assert!((back[0] - x).hypot(back[1] - y) < 1.0, "{back:?}");
    assert_eq!(r.ask(Command::TeleBack, 1), ["Você ainda não usou o teleporte"]);
}

#[test]
fn clock_weather_lights_and_sea_go_back() {
    let mut r = Run::new();
    let minute = std::rc::Rc::new(std::cell::Cell::new(2000u64));
    let m = minute.clone();
    *r.api.extra.borrow_mut() = Some(Box::new(move |_, native, args| match native {
        id::CLOCK_RATE => Some([m.get(), 0]),
        id::SET_CLOCK_RATE => { m.set(args[0]); Some([0, 0]) }
        _ => None,
    }));
    assert_eq!(r.ask(Command::ClockStep(-15), 1), ["Agora são 23:05"]);
    assert_eq!(r.api.last(id::SET_CLOCK).unwrap(), [23, 5, 0, 0]);
    r.menu.choices[Choice::ClockSpeed as usize] = 3;
    r.menu.choices[Choice::Sea as usize] = 4;
    r.menu.toggles[Toggle::HoldWeather as usize] = true;
    r.menu.toggles[Toggle::FarDark as usize] = true;
    assert!(r.ticks(40).is_empty());
    assert_eq!(minute.get(), 100);
    assert_eq!(r.api.last(id::SEA).unwrap(), [12, 1]);
    r.menu.choices[Choice::ClockSpeed as usize] = 4;
    r.ticks(1);
    assert_eq!(minute.get(), 4000);
    r.menu.all_off();
    r.ticks(1);
    assert_eq!(minute.get(), 2000);
    assert_eq!(r.api.last(id::SEA).unwrap(), [0xFFFF_FFFF, 1]);
    for native in [id::HOLD_WEATHER, id::FAR_LIGHTS] { assert_eq!(r.api.last(native).unwrap(), [0]) }
    r.api.calls.borrow_mut().clear();
    r.ticks(40);
    assert_eq!(count(&r, id::SEA) + count(&r, id::SET_CLOCK_RATE) + count(&r, id::HOLD_WEATHER), 0);
}

#[test]
fn a_missing_function_is_told() {
    let mut r = Run::new();
    r.api.missing.set(true);
    r.menu.choices[Choice::Sea as usize] = 1;
    assert_eq!(r.ticks(40), ["Esta versão do jogo não tem essa função"]);
    r.menu.toggles[Toggle::HoldWeather as usize] = true;
    assert_eq!(r.ticks(40), ["Esta versão do jogo não tem essa função"]);
    r.menu.choices[Choice::ClockSpeed as usize] = 1;
    assert_eq!(r.ticks(40), ["Não consegui ler o relógio do jogo"]);
    assert_eq!(r.ask(Command::Object(0), 5), ["Personagem indisponível agora"]);
}

/// Usa tudo daqui e, com MARESIA_CALLS_MUNDO, grava as funções chamadas para conferir as assinaturas.
#[test]
fn everything_here_runs_together() {
    let mut r = creating();
    for t in [Toggle::FarDark, Toggle::HoldWeather, Toggle::Loose, Toggle::Armed] { r.menu.toggles[t as usize] = true; }
    r.menu.choices[Choice::Sea as usize] = 2;
    r.menu.choices[Choice::ClockSpeed as usize] = 1;
    for mood in 0..4 {
        r.menu.choices[Choice::Mood as usize] = mood;
        r.ask(Command::Person(false), 10);
        r.ask(Command::Animal(0), 10);
    }
    r.ask(Command::Object(1), 10);
    r.ask(Command::PutDown, 1);
    r.ask(Command::Ramp, 10);
    r.ask(Command::ClockStep(1), 1);
    r.menu.toggles[Toggle::FreeCam as usize] = true;
    r.menu.toggles[Toggle::CamAim as usize] = true;
    r.ask(Command::CamMark, 40);
    r.ask(Command::CamOrbit, 40);
    r.menu.all_off();
    r.ask(Command::ObjectClear, 40);
    r.ask(Command::PeopleClear, 40);
    let seen: std::collections::BTreeSet<_> = r.api.calls.borrow().iter().map(|c| (c.0, c.1.len())).collect();
    assert!(seen.len() > 40);
    if let Ok(path) = std::env::var("MARESIA_CALLS_MUNDO") {
        std::fs::write(path, seen.iter().map(|(h, n)| format!("{h:016X} {n}\n")).collect::<String>()).unwrap();
    }
}

fn away(r: &mut Run) {
    r.frame += 1;
    let (t, c, q) = take(&mut r.menu);
    r.engine.tick(&Game(&r.api), r.frame, 0.016, false, t, c, q);
}

#[test]
fn objects_taken_by_a_loading_do_not_count_in_the_limit() {
    let mut r = creating();
    for _ in 0..2 { r.ask(Command::Looping, 300); }
    assert!(r.ask(Command::Looping, 1)[0].starts_with("São no máximo"));
    away(&mut r);
    *r.api.extra.borrow_mut() = Some(Box::new(|_, h, a| match h {
        id::EXISTS if a[0] >= 0x1000 => Some([0, 0]),
        id::MODEL_VALID => Some([1, 0]),
        _ => None,
    }));
    r.ticks(80);
    assert_eq!(r.ask(Command::Looping, 1), ["Montando o looping..."]);
}

#[test]
fn undoing_an_object_on_its_way_keeps_the_one_before() {
    let mut r = creating();
    r.ask(Command::Object(0), 8);
    r.ask(Command::PutDown, 1);
    r.menu.push(Command::Object(1));
    assert_eq!(r.ask(Command::ObjectUndo, 1)[1], "Apagado");
    r.ticks(20);
    assert_eq!(count(&r, id::DELETE_ANY) + 1, count(&r, id::CREATE_OBJECT).max(1));
    r.ask(Command::ObjectUndo, 1);
    assert_eq!(count(&r, id::DELETE_ANY), count(&r, id::CREATE_OBJECT));
}

#[test]
fn flying_turned_off_while_loading_puts_you_back() {
    let mut r = Run::new();
    r.menu.toggles[Toggle::Fly as usize] = true;
    r.ticks(20);
    assert_eq!(r.api.last(id::FREEZE).unwrap()[2], 1);
    away(&mut r);
    r.menu.toggles[Toggle::Fly as usize] = false;
    r.ticks(80);
    assert_eq!(r.api.last(id::FREEZE).unwrap()[..3], [ME[0], ME[1], 0]);
    assert_eq!(r.api.last(id::HAS_GRAVITY).unwrap()[2], 1);
}

#[test]
fn protection_turned_off_while_loading_does_not_stay() {
    let mut r = Run::new();
    r.menu.toggles[Toggle::God as usize] = true;
    r.ticks(20);
    assert_eq!(r.api.last(id::INVINCIBLE).unwrap()[2], 1);
    away(&mut r);
    r.menu.toggles[Toggle::God as usize] = false;
    r.ticks(80);
    assert_eq!(r.api.last(id::INVINCIBLE).unwrap()[2], 0);
}

#[test]
fn all_off_gives_the_wheel_back() {
    let mut r = Run::new();
    r.api.in_car.set(true);
    r.ask(Command::DriveAround, 5);
    let before = count(&r, id::STOP_TASKS);
    r.ask(Command::AllOff, 5);
    assert_eq!(count(&r, id::STOP_TASKS), before + 1);
    assert_eq!(r.ask(Command::DriveStop, 1), ["O piloto automático não está ligado"]);
}
