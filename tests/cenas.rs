//! Cenas prontas, minhas cenas, perseguição viva, desafio do dia e piloto até um lugar, no jogo de mentira.

mod falso;

use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::rc::Rc;

use falso::*;
use maresia::cenas::{Face, Job, Piece, Plan, SCENES, bearing};
use maresia::data::{REGIONS, WEATHERS};
use maresia::desafio_dia::{CARS, Daily, STOPS, clock, course};
use maresia::engine::{Notes, take};
use maresia::game::{BUILD, Entity, Game, NONE, id, joaat, vector};
use maresia::gente::ANIMALS;
use maresia::menu::*;
use maresia::minhas_cenas::{MOST, Moments};
use maresia::objetos::OBJECTS;
use pengvin_mod::vehicles::VEHICLES;

const CUTSCENE: u64 = 0x5729_0336_25ED_A6F2;
const DANCE: u64 = 0xEDD6_EAB0_ADB4_ABC9;
const HOME: [f32; 3] = [10.0, 20.0, 5.0];

/// O mundo do teste: quem nasceu, quem sumiu, onde a pessoa está sentada, o clima, a hora e as estrelas.
#[derive(Default)]
struct World {
    born: Cell<u64>,
    alive: RefCell<BTreeSet<u64>>,
    cars: RefCell<BTreeSet<u64>>,
    seat: Cell<Entity>,
    minutes: Cell<u32>,
    sky: Cell<u32>,
    stars: Cell<u64>,
    cutscene: Cell<bool>,
    timer: Cell<u64>,
    dead: Cell<bool>,
    /// O jogo não tem este modelo.
    refuse: Cell<u64>,
    car_at: Cell<Option<[f32; 3]>>,
}

fn world() -> (Run, Rc<World>) {
    let r = Run::new();
    r.api.poke(0x20_5000 + 136 * 5 + 0x10, 0x5A67_CA80_1EB4_3EC7);
    let w = Rc::new(World::default());
    w.minutes.set(14 * 60 + 5);
    w.sky.set(joaat("am_sunny"));
    let me = Rc::clone(&w);
    *r.api.extra.borrow_mut() = Some(Box::new(move |fake, native, args| {
        let w = &me;
        Some(match native {
            id::MODEL_VALID => [u64::from(args[0] != w.refuse.get()), 0],
            id::CREATE_PED | id::CREATE_OBJECT | id::CREATE_CAR => {
                let e = 0x1000 + w.born.get();
                w.born.set(w.born.get() + 1);
                w.alive.borrow_mut().insert(e);
                if native == id::CREATE_CAR {
                    w.cars.borrow_mut().insert(e);
                }
                fake.poke(0x30_0010, 5 << 16);
                fake.poke(0x30_0028, e);
                fake.poke(0x30_0030, if native == id::CREATE_PED { 0xA } else { 0xB });
                [0x30_0000, 0]
            }
            id::DELETE_PED | id::DELETE_ANY | id::DELETE_CAR => {
                w.alive.borrow_mut().remove(&unsafe { *(args[0] as *const u64) });
                [0, 0]
            }
            id::EXISTS if args[0] >= 0x1000 => [u64::from(w.alive.borrow().contains(&args[0])), 0],
            id::IS_PED if args[0] >= 0x1000 => [u64::from(args[1] == 0xA), 0],
            id::IS_VEHICLE if args[0] >= 0x1000 => [u64::from(w.cars.borrow().contains(&args[0])), 0],
            id::COORDS if args[0] >= 0x1000 && w.car_at.get().is_some() => vector(w.car_at.get()?),
            id::VEHICLE => w.seat.get(),
            id::PUT_IN_CAR => {
                w.seat.set([args[2], args[3]]);
                [0, 0]
            }
            id::STOP_NOW => {
                w.seat.set(NONE);
                [0, 0]
            }
            id::HOURS => [u64::from(w.minutes.get() / 60), 0],
            id::MINUTES => [u64::from(w.minutes.get() % 60), 0],
            id::SET_CLOCK => {
                w.minutes.set((args[0] * 60 + args[1]) as u32);
                [0, 0]
            }
            id::NEXT_WEATHER => [u64::from(w.sky.get()), 0],
            id::WEATHER => {
                w.sky.set(args[0] as u32);
                [0, 0]
            }
            id::WANTED => [w.stars.get(), 0],
            id::CLEAR_WANTED => {
                w.stars.set(0);
                [0, 0]
            }
            id::RAISE_WANTED => {
                w.stars.set(args[2]);
                [0, 0]
            }
            id::GAME_TIMER => {
                w.timer.set(w.timer.get() + 8);
                [w.timer.get(), 0]
            }
            id::DEAD => [u64::from(w.dead.get()), 0],
            CUTSCENE => [u64::from(w.cutscene.get()), 0],
            _ => return None,
        })
    }));
    (r, w)
}

/// Um quadro sem jogador: carregando.
fn load(r: &mut Run) -> Notes {
    r.frame += 1;
    let (t, c, q) = take(&mut r.menu);
    r.engine.tick(&Game(&r.api), r.frame, 0.016, false, t, c, q)
}

fn count(r: &Run, native: u64) -> usize {
    r.api.calls.borrow().iter().filter(|c| c.0 == native).count()
}

fn scene(name: &str) -> usize {
    SCENES.iter().position(|s| s.name == name).unwrap()
}

fn close(a: [f32; 3], b: [f32; 3]) -> bool {
    (0..3).all(|i| (a[i] - b[i]).abs() < 0.1)
}

#[test]
fn scenes_only_use_what_the_mod_already_has() {
    let places: Vec<_> = REGIONS.iter().flat_map(|r| &r.groups).flat_map(|g| &g.places).collect();
    let known = |name: &str, at: [f32; 2]| places.iter().any(|p| p.name == name && p.at[..2] == at);
    let car = |m: &str| VEHICLES.iter().any(|v| v.model == m);
    for s in &SCENES {
        assert!(known(s.place, s.at), "{}", s.place);
        assert!(car(s.car) && WEATHERS.iter().any(|w| w.1 == s.weather) && s.hour < 24 && s.stars < 6, "{}", s.name);
        let mut cars = 1;
        for p in s.cast {
            match *p {
                Piece::Car(m, ..) => {
                    assert!(car(m), "{m}");
                    cars += 1;
                }
                Piece::Person(kind, ..) => assert!(kind < maresia::gente::KINDS.len()),
                Piece::Animal(n, ..) => assert!(ANIMALS.iter().any(|a| a.0 == n && !a.2), "{n}"),
                Piece::Thing(n, ..) => assert!(OBJECTS.iter().any(|o| o.1 == n), "{n}"),
                Piece::Ramp(..) => {}
            }
        }
        assert!(cars <= 5 && s.cast.len() <= 16, "{}: leve", s.name);
    }
    for (name, at) in STOPS {
        assert!(known(name, at), "{name}");
    }
    assert!(CARS.iter().all(|m| car(m)));
}

#[test]
fn every_scene_is_built_and_undone_whole() {
    for (i, s) in SCENES.iter().enumerate() {
        let (mut r, w) = world();
        w.stars.set(1);
        let mut notes = r.ask(Command::Scene(i), 1);
        assert_eq!(notes, [format!("Montando: {}", s.name)]);
        assert!(matches!(r.engine.hud.job, Some(Job::Build(n, _)) if n == s.name));
        notes = r.ticks(400);
        assert!(notes.contains(&format!("Cena pronta: {}", s.name)), "{notes:?}");
        assert_eq!(r.engine.hud.job, None);
        assert_eq!(w.alive.borrow().len(), s.cast.len() + 1, "{}", s.name);
        assert_eq!((w.minutes.get(), w.sky.get()), (s.hour * 60 + s.minute, joaat(s.weather)));
        assert_eq!(w.stars.get(), if s.stars > 0 { u64::from(s.stars) } else { 1 });
        assert_ne!(w.seat.get(), NONE, "já no volante");
        assert!((r.api.at.get()[0] - s.at[0]).abs() < 1.0);

        let mut notes = r.ask(Command::SceneUndo, 1);
        notes.extend(r.ticks(120));
        assert!(notes.contains(&"Cena desfeita".to_owned()), "{notes:?}");
        assert!(w.alive.borrow().is_empty(), "{}: sobrou {:?}", s.name, w.alive.borrow());
        assert_eq!((w.minutes.get(), w.sky.get(), w.stars.get()), (14 * 60 + 5, joaat("am_sunny"), 1));
        assert!(close(r.api.at.get(), HOME), "{:?}", r.api.at.get());
        assert_eq!(r.ask(Command::SceneUndo, 1), ["Nenhuma cena montada"]);
        // Desfeita, nada mais é chamado por causa dela.
        r.ticks(700);
        r.api.calls.borrow_mut().clear();
        r.ticks(60);
        let mut left: BTreeSet<u64> = r.api.calls.borrow().iter().map(|c| c.0).collect();
        // A proteção da volta dura dez segundos de verdade.
        left.retain(|n| ![id::INVINCIBLE, id::CAN_BE_DAMAGED].contains(n));
        assert_eq!(left, BTreeSet::from([id::PLAYER_PED]));
    }
}

#[test]
fn undo_leaves_what_the_scene_did_not_make() {
    let (mut r, w) = world();
    r.ask(Command::Animal(0), 40);
    r.ask(Command::Weather(3), 1);
    let mine = *w.alive.borrow().iter().next().unwrap();
    r.ask(Command::Scene(scene("Noite dos zumbis")), 400);
    assert_eq!(w.alive.borrow().len(), 14);
    r.ask(Command::SceneUndo, 120);
    assert_eq!(*w.alive.borrow(), BTreeSet::from([mine]));
    // O clima que a pessoa tinha escolhido volta escolhido.
    assert_eq!(r.api.last(id::WEATHER).unwrap()[..3], [u64::from(joaat(WEATHERS[3].1)), 1, 1]);
}

#[test]
fn a_missing_piece_does_not_stop_the_scene() {
    let (mut r, w) = world();
    let tiger = ANIMALS.iter().find(|a| a.0 == "Tigre").unwrap().1;
    w.refuse.set(maresia::game::model_key(tiger));
    let notes = r.ask(Command::Scene(scene("Apocalipse de animais")), 400);
    assert!(notes.contains(&"Cena pronta, mas faltou 1 peça".to_owned()), "{notes:?}");
    assert_eq!(w.alive.borrow().len(), 9);
    r.ask(Command::SceneUndo, 120);
    assert!(w.alive.borrow().is_empty());
}

#[test]
fn undo_in_the_middle_leaves_nothing_behind() {
    // Em cada momento da montagem.
    for after in [1, 5, 30, 50, 60, 75, 90] {
        let (mut r, w) = world();
        r.ask(Command::Scene(scene("Baile na praia")), after);
        r.ask(Command::SceneUndo, 300);
        assert!(w.alive.borrow().is_empty(), "{after}: {:?}", w.alive.borrow());
        assert_eq!((w.minutes.get(), w.sky.get()), (14 * 60 + 5, joaat("am_sunny")), "{after}");
        assert!(close(r.api.at.get(), HOME), "{after}: {:?}", r.api.at.get());
        assert_eq!(r.engine.hud.job, None);
    }
}

#[test]
fn a_second_scene_replaces_the_first_and_undo_goes_to_the_start() {
    let (mut r, w) = world();
    r.ask(Command::Scene(scene("Fuga na tempestade")), 200);
    assert_eq!(w.stars.get(), 4);
    let i = scene("Manhã no pântano");
    let notes = r.ask(Command::Scene(i), 400);
    assert!(notes.iter().any(|n| n.starts_with("Cena pronta")), "{notes:?}");
    assert_eq!((w.stars.get(), w.alive.borrow().len()), (0, SCENES[i].cast.len() + 1));
    r.ask(Command::SceneUndo, 120);
    assert!(w.alive.borrow().is_empty() && close(r.api.at.get(), HOME));
    assert_eq!((w.minutes.get(), w.sky.get()), (14 * 60 + 5, joaat("am_sunny")));
}

#[test]
fn loading_midway_or_after_ends_the_scene() {
    for after in [1, 40, 60, 80, 400] {
        let (mut r, w) = world();
        r.ask(Command::Scene(scene("Baile na praia")), after);
        load(&mut r);
        w.seat.set(NONE);
        let made = w.born.get();
        let notes = r.ticks(200);
        assert!(w.alive.borrow().is_empty(), "{after}: {:?}", w.alive.borrow());
        assert_eq!(w.sky.get(), joaat("am_sunny"), "{after}");
        assert!(w.born.get() <= made + 1 && r.engine.hud.job.is_none());
        assert!(after == 1 || notes.contains(&"O carregamento encerrou a cena".to_owned()), "{after}: {notes:?}");
        assert_eq!(r.ask(Command::SceneUndo, 1), ["Nenhuma cena montada"]);
    }
}

#[test]
fn all_off_cleans_up_but_keeps_the_seat_until_you_leave() {
    let (mut r, w) = world();
    r.ask(Command::Scene(scene("Fuga na tempestade")), 300);
    let car = w.seat.get();
    r.ask(Command::AllOff, 5);
    assert_eq!((w.stars.get(), w.sky.get(), w.minutes.get()), (0, joaat("am_sunny"), 14 * 60 + 5));
    assert_eq!(*w.alive.borrow(), BTreeSet::from([car[0]]), "ninguém cai de um carro andando");
    w.seat.set(NONE);
    r.ticks(40);
    assert!(w.alive.borrow().is_empty());
}

#[test]
fn never_starts_in_a_mission_or_cutscene_and_steps_aside_for_one() {
    let (mut r, w) = world();
    w.cutscene.set(true);
    assert_eq!(r.ask(Command::Scene(0), 5), ["Espere a cena acabar"]);
    w.cutscene.set(false);
    for flag in [0x098F_84A8u64, 0x09E4_0E38] {
        r.api.poke(0x1000_0000 + flag, 1);
        assert_eq!(r.ask(Command::Scene(0), 5), ["Termine a missão ou atividade antes"]);
        r.api.poke(0x1000_0000 + flag, 0);
    }
    assert_eq!((w.born.get(), count(&r, id::TELEPORT)), (0, 0));
    r.ask(Command::Scene(0), 400);
    w.cutscene.set(true);
    let notes = r.ticks(60);
    assert!(notes.contains(&"O jogo começou outra coisa: desfiz a cena".to_owned()), "{notes:?}");
    assert_eq!(w.sky.get(), joaat("am_sunny"));
    assert!(w.alive.borrow().len() <= 1);
}

#[test]
fn a_scene_from_your_car_gives_the_seat_back() {
    let (mut r, w) = world();
    w.seat.set(CAR);
    r.ask(Command::Scene(scene("Fuga na tempestade")), 300);
    assert!(w.seat.get()[0] >= 0x1000);
    r.ask(Command::SceneUndo, 150);
    assert_eq!(w.seat.get(), CAR);
}

#[test]
fn no_ground_there_means_no_scene() {
    let (mut r, w) = world();
    r.api.ground.set(false);
    let notes = r.ask(Command::Scene(0), 2500);
    assert!(notes.iter().any(|n| n.contains("te trouxe de volta")), "{notes:?}");
    assert_eq!((w.born.get(), w.minutes.get(), w.sky.get()), (0, 14 * 60 + 5, joaat("am_sunny")));
    assert_eq!(r.ask(Command::SceneUndo, 1), ["Nenhuma cena montada"]);
}

#[test]
fn people_wait_for_the_scene_and_then_act_together() {
    let (mut r, _w) = world();
    let i = scene("Baile na praia");
    r.ask(Command::Scene(i), 1);
    while matches!(r.engine.hud.job, Some(Job::Build(..))) {
        assert_eq!(count(&r, DANCE), 0);
        r.ticks(1);
    }
    let dancers = SCENES[i].cast.iter().filter(|p| matches!(p, Piece::Person(..))).count();
    assert_eq!(count(&r, DANCE), dancers);
    assert_eq!(r.api.last(DANCE).unwrap().len(), 8);
}

#[test]
fn the_race_grid_faces_the_open_side() {
    // Só há chão plano para o leste.
    let (mut r, _w) = world();
    let answer = r.api.extra.take().unwrap();
    *r.api.extra.borrow_mut() = Some(Box::new(move |fake, native, args| {
        if native == id::GROUND_Z {
            let (x, y) = (f32::from_bits(args[0] as u32), f32::from_bits((args[0] >> 32) as u32));
            let east = (y - 2325.4).abs() < 12.0 && x > -6745.0;
            unsafe { (args[2] as *mut u64).write(u64::from((if east { 7.0f32 } else { 40.0 }).to_bits())) };
            return Some([1, 0]);
        }
        answer(fake, native, args)
    }));
    r.ask(Command::Scene(scene("Corrida na chuva")), 500);
    let turn = r.api.calls.borrow().iter().filter(|c| c.0 == id::SET_ROTATION).map(|c| f32::from_bits(c.1[3] as u32)).next().unwrap();
    assert!((turn.rem_euclid(std::f32::consts::TAU) - 1.5 * std::f32::consts::PI).abs() < 0.01, "{turn}");
}

// ---- minhas cenas ----

#[test]
fn a_moment_is_saved_loaded_and_deleted() {
    let dir = std::env::temp_dir().join(format!("maresia-cenas-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let file = dir.join("cenas.txt");
    let _ = std::fs::remove_file(&file);
    let (mut r, w) = world();
    r.engine.moments = Moments::open(file.clone());
    w.sky.set(joaat("am_fog"));
    let notes = r.ask(Command::KeepScene, 1);
    assert!(notes[0].starts_with("Cena guardada: ") && notes[0].ends_with("14:05"), "{notes:?}");
    assert_eq!(r.ask(Command::KeepScene, 1), ["Este momento já está guardado"]);
    let m = Moments::open(file.clone()).list()[0].clone();
    assert_eq!((m.minutes, m.weather, &m.car), (14 * 60 + 5, joaat("am_fog"), &None));
    assert_eq!(m.plan().face, Face::Turn(0.0));

    r.api.at.set([900.0, 900.0, 5.0]);
    (w.minutes.set(60), w.sky.set(joaat("am_rain")));
    let notes = r.ask(Command::MyScene(m.id()), 200);
    assert!(notes.iter().any(|n| n.starts_with("Cena pronta")), "{notes:?}");
    assert!(close(r.api.at.get(), HOME));
    assert_eq!((w.minutes.get(), w.sky.get(), w.born.get()), (14 * 60 + 5, joaat("am_fog"), 0));
    r.ask(Command::SceneUndo, 120);
    assert!(close(r.api.at.get(), [900.0, 900.0, 5.0]));
    assert_eq!((w.minutes.get(), w.sky.get()), (60, joaat("am_rain")));

    assert!(r.ask(Command::ForgetScene(m.id()), 1)[0].starts_with("Cena apagada: "));
    assert_eq!(r.ask(Command::ForgetScene(m.id()), 1), ["Esta cena já foi apagada"]);
    assert_eq!(r.ask(Command::MyScene(m.id()), 1), ["Esta cena já foi apagada"]);
    assert!(Moments::open(file).list().is_empty());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_damaged_file_keeps_the_good_lines_and_a_copy() {
    let dir = std::env::temp_dir().join(format!("maresia-cenas-ruim-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let file = dir.join("cenas.txt");
    let car = VEHICLES[0].model;
    let good = format!("1 2 3|0.5|600|0000ABCD|{car}|0000000A|00000001,000000FF|Praia, 10:00");
    let bad = "lixo\n1 2|0|1|0|-|0||x\nNaN 2 3|0|1|0|-|0||x\n1 2 3|0|9999|0|-|0||x\n1 2 3|0|1|0|naotem|0||x\n1 2 3|0|1|0|-|0||\n";
    std::fs::write(&file, format!("{bad}{good}\n")).unwrap();
    let m = Moments::open(file.clone());
    assert_eq!(m.list().len(), 1);
    let one = &m.list()[0];
    assert_eq!((one.at, one.name, one.car.as_ref().unwrap().parts.len()), ([1.0, 2.0, 3.0], "Praia, 10:00", 2));
    assert!(std::fs::read_to_string(file.with_extension("antigo")).unwrap().contains("lixo"));
    // Cheio: o que passa do limite não some sem cópia.
    let many: String = (0..MOST + 3).map(|i| format!("{i} 2 3|0|1|0|-|0||cena {i}\n")).collect();
    std::fs::write(&file, many).unwrap();
    assert!(Moments::open(file.clone()).full());
    std::fs::write(&file, [0xFF, 0xFE, 0x00]).unwrap();
    assert!(Moments::open(file).list().is_empty());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn saved_scenes_show_up_in_the_menu() {
    let mut m = Menu::default();
    m.set_moments(vec![("Muscle Sands, 19:05", 7)]);
    m.open = true;
    m.extra();
    "muscle sands, 19".chars().for_each(|c| {
        m.write(c);
    });
    assert!(m.view().unwrap().rows.iter().any(|r| r.label == "Muscle Sands, 19:05"));
}

// ---- perseguição viva ----

fn chase(stars: u64) -> (Run, Rc<World>) {
    let (mut r, w) = world();
    r.menu.toggles[Toggle::LiveChase as usize] = true;
    r.ticks(5);
    w.stars.set(stars);
    (r, w)
}

#[test]
fn the_storm_grows_with_the_stars_and_clears_when_you_escape() {
    let (mut r, w) = chase(6);
    let mut skies = Vec::new();
    let mut last = r.frame;
    for _ in 0..90 * 60 {
        let was = w.sky.get();
        r.ticks(1);
        if w.sky.get() != was {
            // No máximo uma troca a cada vários segundos.
            assert!(skies.is_empty() || r.frame - last > 400, "{}", r.frame - last);
            (last, _) = (r.frame, skies.push(w.sky.get()));
        }
    }
    let names = ["am_clouds", "am_overcast", "am_drizzle", "am_rain", "am_thunder_storm", "am_hurricane"];
    assert_eq!(skies, names.map(joaat));
    assert_eq!(w.minutes.get(), 21 * 60 + 30);
    assert_eq!(r.api.last(id::WIND).unwrap(), [u64::from(14.0f32.to_bits())]);
    assert!((3..20).contains(&count(&r, id::LIGHTNING)));

    w.stars.set(0);
    let mut dawn = false;
    let mut notes = Vec::new();
    for _ in 0..180 * 60 {
        notes.extend(r.ticks(1));
        dawn |= w.minutes.get() == 6 * 60 + 30 && w.sky.get() == joaat("am_clear");
    }
    assert!(dawn, "amanhece com céu limpo");
    assert_eq!(notes, ["Despistou: o tempo abriu"]);
    assert_eq!(w.sky.get(), joaat("am_sunny"));
    assert!(w.minutes.get().abs_diff(14 * 60 + 5) < 30, "{}", w.minutes.get());
    assert_eq!(r.api.last(id::WIND).unwrap(), [u64::from((-1.0f32).to_bits())]);
}

#[test]
fn few_stars_only_bring_wind_and_clouds_and_one_brings_nothing() {
    let (mut r, w) = chase(1);
    r.ticks(1200);
    assert_eq!((count(&r, id::WEATHER), count(&r, id::WIND), count(&r, id::SET_CLOCK)), (0, 0, 0));
    w.stars.set(2);
    r.ticks(60 * 60);
    assert_eq!((w.sky.get(), w.minutes.get()), (joaat("am_overcast"), 14 * 60 + 5));
    assert_eq!(count(&r, id::LIGHTNING), 0);
}

#[test]
fn what_you_hold_is_respected() {
    let (mut r, w) = chase(5);
    r.menu.toggles[Toggle::HoldWeather as usize] = true;
    r.menu.toggles[Toggle::FreezeClock as usize] = true;
    r.menu.choices[Choice::Wind as usize] = 1;
    r.ticks(60 * 60);
    assert_eq!((count(&r, id::WEATHER), count(&r, id::SET_CLOCK)), (0, 0));
    assert_eq!(r.api.last(id::WIND).unwrap(), [0]);
    w.stars.set(0);
    r.ticks(120 * 60);
    assert_eq!((count(&r, id::WEATHER), w.minutes.get()), (0, 14 * 60 + 5));
}

#[test]
fn turning_it_off_loading_or_your_own_choice_end_the_storm() {
    // Desligar devolve na hora.
    let (mut r, w) = chase(6);
    r.ticks(40 * 60);
    r.menu.toggles[Toggle::LiveChase as usize] = false;
    r.ticks(2);
    assert_eq!((w.sky.get(), w.minutes.get()), (joaat("am_sunny"), 14 * 60 + 5));
    assert_eq!(r.api.last(id::WIND).unwrap(), [u64::from((-1.0f32).to_bits())]);
    // "Desligar tudo" também.
    let (mut r, w) = chase(6);
    r.ticks(40 * 60);
    r.ask(Command::AllOff, 2);
    assert_eq!((w.sky.get(), w.minutes.get()), (joaat("am_sunny"), 14 * 60 + 5));
    // Morreu ou foi preso: o clima volta, e a hora é a do jogo.
    let (mut r, w) = chase(6);
    r.ticks(40 * 60);
    load(&mut r);
    (w.stars.set(0), w.minutes.set(8 * 60));
    r.ticks(80);
    assert_eq!((w.sky.get(), w.minutes.get()), (joaat("am_sunny"), 8 * 60));
    // Escolheu um clima no meio: ele fica.
    let (mut r, w) = chase(6);
    r.ticks(20 * 60);
    r.ask(Command::Weather(0), 30 * 60);
    assert_eq!(w.sky.get(), joaat(WEATHERS[0].1));
    w.stars.set(0);
    let notes = r.ticks(150 * 60);
    assert_eq!(notes, ["Despistou: o tempo abriu"]);
    assert_eq!(w.sky.get(), joaat(WEATHERS[0].1));
}

#[test]
fn the_storm_stays_out_of_missions() {
    let (mut r, w) = chase(6);
    w.cutscene.set(true);
    r.ticks(20 * 60);
    assert_eq!((count(&r, id::WEATHER), count(&r, id::SET_CLOCK), count(&r, id::WIND)), (0, 0, 0));
    w.cutscene.set(false);
    r.ticks(40 * 60);
    assert_ne!(w.sky.get(), joaat("am_sunny"));
    r.api.poke(0x1000_0000 + 0x098F_84A8, 1);
    r.ticks(60);
    assert_eq!((w.sky.get(), w.minutes.get()), (joaat("am_sunny"), 14 * 60 + 5));
}

// ---- desafio do dia ----

#[test]
fn the_same_day_is_the_same_course_and_days_differ() {
    let mut seen = BTreeSet::new();
    for day in 20_000..20_400 {
        let c = course(day);
        assert_eq!(c, course(day));
        assert_ne!(c.from, c.to);
        let (a, b) = (STOPS[c.from].1, STOPS[c.to].1);
        assert!((1200.0..3600.0).contains(&(a[0] - b[0]).hypot(a[1] - b[1])), "{day}: {} a {}", STOPS[c.from].0, STOPS[c.to].0);
        assert!(!c.sky().is_empty() && c.plan().car.is_some() && c.minutes < 1440);
        seen.insert((c.car, c.from, c.to));
    }
    assert!(seen.len() > 300, "{}", seen.len());
    // Um dia conhecido: se isto mudar, versões diferentes do mod correm percursos diferentes.
    println!("{:?}", course(20_810));
    assert_eq!((clock(83.24).as_str(), clock(59.97).as_str()), ("1:23.2", "1:00.0"));
}

#[test]
fn the_race_runs_is_timed_and_kept() {
    let file = std::env::temp_dir().join(format!("maresia-dia-{}.txt", std::process::id()));
    let _ = std::fs::write(&file, "lixo\n20800 = 90.5\n20801 = NaN\n20802 = -3\n");
    let (mut r, w) = world();
    r.engine.daily.open(file.clone());
    r.engine.day = 20_810;
    assert_eq!(r.ask(Command::DayBest, 1), ["Ninguém correu hoje ainda"]);
    let run = |r: &mut Run, slow: u32| {
        w.car_at.set(Some([0.0, 0.0, 5.0]));
        let notes = r.ask(Command::DayRun, 200);
        assert!(notes.iter().any(|n| n.ends_with("O tempo começa quando você arrancar")), "{notes:?}");
        r.ticks(60);
        assert_eq!(r.engine.hud.job, None, "parado não conta");
        w.car_at.set(Some([20.0, 0.0, 5.0]));
        r.ticks(slow);
        assert!(matches!(r.engine.hud.job, Some(Job::Race { .. })));
        w.car_at.set(Some(course(20_810).goal().1));
        r.ticks(3)
    };
    assert!(run(&mut r, 300)[0].starts_with("Melhor tempo de hoje: "));
    let best = r.engine.daily.of(20_810).unwrap();
    assert!(run(&mut r, 600)[0].starts_with("Chegou em "));
    assert!(run(&mut r, 100)[0].starts_with("Melhor tempo de hoje: "));
    assert!(r.engine.daily.of(20_810).unwrap() < best);
    let mut again = Daily::default();
    again.open(file.clone());
    assert_eq!((again.of(20_800), again.of(20_801), again.of(20_802)), (Some(90.5), None, None));
    assert!(again.of(20_810).is_some());
    // Com ajuda não vale.
    r.menu.choices[Choice::Power as usize] = 3;
    assert!(run(&mut r, 20)[0].ends_with("(com ajuda, não vale)"));
    // Desistir, e um carregamento no meio.
    r.menu.choices[Choice::Power as usize] = 0;
    r.ask(Command::DayRun, 200);
    assert_eq!(r.ask(Command::DayRun, 1), ["Desafio encerrado. Desfazer a cena te leva de volta"]);
    r.ask(Command::DayRun, 200);
    load(&mut r);
    w.seat.set(NONE);
    r.ticks(100);
    assert!(!r.engine.daily.on() && w.alive.borrow().is_empty());
    let _ = std::fs::remove_file(file);
}

#[test]
fn the_arrow_points_at_the_finish() {
    let at = [0.0, 0.0, 0.0];
    // De frente para o norte.
    assert_eq!(bearing(at, 0.0, [0.0, 10.0, 0.0]), 0);
    assert_eq!(bearing(at, 0.0, [10.0, 0.0, 0.0]), 4);
    assert_eq!(bearing(at, 0.0, [0.0, -10.0, 0.0]), 8);
    assert_eq!(bearing(at, 0.0, [-10.0, 0.0, 0.0]), 12);
    // De frente para o leste, o leste é à frente.
    assert_eq!(bearing(at, -std::f32::consts::FRAC_PI_2, [10.0, 0.0, 0.0]), 0);
}

// ---- piloto automático ----

#[test]
fn autopilot_goes_to_a_place_without_a_waypoint() {
    let (mut r, w) = world();
    assert_eq!(r.ask(Command::DriveSpot([500.0, 600.0, 0.0], "Praia"), 1), ["Entre em um veículo primeiro"]);
    w.seat.set(CAR);
    let answer = r.api.extra.take().unwrap();
    *r.api.extra.borrow_mut() = Some(Box::new(move |fake, native, args| match native {
        id::NEAR_ROAD => {
            unsafe { (args[2] as *mut [u64; 2]).write(vector([510.0, 600.0, 4.0])) };
            Some([1, 0])
        }
        id::WAYPOINT_ACTIVE => Some([0, 0]),
        _ => answer(fake, native, args),
    }));
    assert_eq!(r.ask(Command::DriveSpot([500.0, 600.0, 0.0], "Praia"), 1), ["Dirigindo até Praia"]);
    let a = r.api.last(id::DRIVE_THERE).unwrap();
    assert_eq!((a.len(), &a[..4], &a[4..6]), (12, &[ME[0], ME[1], CAR[0], CAR[1]][..], &vector([510.0, 600.0, 4.0])[..]));
    assert!(r.ticks(60).is_empty(), "sem marcador, segue");
    r.menu.choices[Choice::DriveSpeed as usize] = 1;
    r.ticks(20);
    assert_eq!((count(&r, id::DRIVE_THERE), count(&r, id::DRIVE)), (2, 0));
    r.api.at.set([505.0, 600.0, 5.0]);
    assert_eq!(r.ticks(20), ["Chegamos"]);
    assert_eq!(r.ask(Command::DriveSpot([500.0, 600.0, 0.0], "Praia"), 1), ["Você já está lá"]);
}

#[test]
fn plans_are_for_the_known_build() {
    assert_eq!(BUILD, Game(&Fake::new()).0.build());
    assert!(SCENES.iter().map(Plan::of).all(|p| p.weather != 0 && p.car.is_some()));
}

/// Todo recado destes módulos tem inglês.
#[test]
fn every_message_has_english() {
    let source = [
        include_str!("../src/cenas.rs"), include_str!("../src/palco.rs"), include_str!("../src/ceu.rs"), include_str!("../src/minhas_cenas.rs"),
        include_str!("../src/perseguicao.rs"), include_str!("../src/desafio_dia.rs"),
    ];
    let mut missing = Vec::new();
    // Rótulos de lista: já conferidos na tela, ou nomes próprios.
    let known = |t: &str| STOPS.iter().any(|s| s.0 == t) || SCENES.iter().any(|s| s.place == t)
        || ANIMALS.iter().any(|a| a.0 == t) || OBJECTS.iter().any(|o| o.1 == t);
    for text in source.iter().flat_map(|s| s.lines()).filter(|l| !l.trim_start().starts_with("//")).flat_map(|l| l.split('"').skip(1).step_by(2)) {
        let mut said = String::new();
        for (i, part) in text.split('{').enumerate() {
            said += if i == 0 { part } else { "7" };
            said += if i == 0 { "" } else { part.split_once('}').map_or("", |p| p.1) };
        }
        let plain = said.contains(' ') && said.chars().next().is_some_and(char::is_uppercase) && !said.contains('|');
        if plain && !known(text) && maresia::idioma::english(&said).is_none() {
            missing.push(text)
        }
    }
    assert!(missing.is_empty(), "{missing:#?}");
}

/// O cartão da montagem e o da corrida, e as páginas novas; com MARESIA_PREVIEW, grava as imagens.
#[test]
fn the_cards_and_pages_are_drawn() {
    use std::time::{Duration, Instant};
    let draw = |name: &str, menu: &Menu| {
        let (mut canvas, mut painter, t) = (pengvin_canvas::ModCanvas::default(), maresia::draw::Painter::default(), Instant::now());
        std::thread::sleep(Duration::from_millis(300));
        let mut last = None;
        for s in 0..200 {
            last = canvas.render((1920, 1080), |o| {
                painter.paint(o, menu.view(), &menu.hud, menu.look(), maresia::draw::Loose::default(), true, t + Duration::from_secs(s));
            });
            if s > 2 && !painter.busy() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let f = last.unwrap();
        if let Ok(dir) = std::env::var("MARESIA_PREVIEW") {
            let mut out = format!("P7\nWIDTH {}\nHEIGHT {}\nDEPTH 4\nMAXVAL 255\nTUPLTYPE RGB_ALPHA\nENDHDR\n", f.size.0, f.size.1).into_bytes();
            out.extend(f.pixels.iter().flatten());
            std::fs::write(format!("{dir}/{name}.pam"), out).unwrap();
        }
        f.pixels
    };
    let hud = |job, clock| {
        let mut m = Menu::default();
        (m.hud.job, m.hud.clock) = (job, clock);
        m
    };
    let build = draw("montando", &hud(Some(Job::Build(SCENES[4].name, 40)), Some((14, 5))));
    assert!(build != draw("hora", &hud(None, Some((14, 5)))));
    let race = |turn| hud(Some(Job::Race { secs: 83, tens: 124, turn }), None);
    assert!(draw("corrida-frente", &race(0)) != draw("corrida-direita", &race(4)));
    let enter = |m: &mut Menu, label: &str| {
        for _ in 0..80 {
            let v = m.view().unwrap();
            if v.rows[v.selected - v.top].label.to_string() == label {
                return m.nav(Nav::Enter);
            }
            m.nav(Nav::Down);
        }
        panic!("não achei {label}");
    };
    for (name, path) in [
        ("cenas", &["Destaques", "Cenas prontas"][..]), ("minhas", &["Destaques", "Cenas prontas", "Minhas cenas"]),
        ("ir", &["Veículos", Page::Drive.title(), "Ir até um lugar"]),
    ] {
        let mut m = Menu::default();
        m.set_moments(vec![("Muscle Sands, 19:05", 7), ("Hope Slough, 06:15", 8)]);
        m.open = true;
        path.iter().for_each(|label| enter(&mut m, label));
        let title = m.view().unwrap().title.to_string();
        assert!(title.ends_with(path[path.len() - 1]), "{title}");
        draw(name, &m);
    }
}

// ---- revisão final ----

#[test]
fn a_boost_on_the_way_does_not_make_the_time_of_the_day() {
    for push in [Command::Boost, Command::CarJump] {
        let (mut r, w) = world();
        r.engine.day = 20_810;
        w.car_at.set(Some([0.0, 0.0, 5.0]));
        r.ask(Command::DayRun, 260);
        w.car_at.set(Some([20.0, 0.0, 5.0]));
        r.ticks(20);
        r.ask(push, 20);
        w.car_at.set(Some(course(20_810).goal().1));
        let notes = r.ticks(3);
        assert!(notes[0].ends_with("(com ajuda, não vale)"), "{notes:?}");
        assert_eq!(r.engine.daily.of(20_810), None);
    }
}

#[test]
fn old_stars_do_not_come_back_after_a_loading_or_in_a_mission() {
    for mission in [false, true] {
        let (mut r, w) = world();
        w.stars.set(2);
        r.ask(Command::Scene(scene("Fuga na tempestade")), 300);
        assert_eq!(w.stars.get(), 4);
        if mission {
            w.cutscene.set(true);
        } else {
            // Morreu: o jogo carrega e já tirou as estrelas.
            load(&mut r);
            w.stars.set(0);
            w.seat.set(NONE);
        }
        r.ticks(200);
        assert_eq!(w.stars.get(), 0, "missão: {mission}");
    }
}

#[test]
fn nobody_else_takes_you_while_a_scene_is_built() {
    let (mut r, _w) = world();
    r.ask(Command::Scene(0), 5);
    // Entre o pedido e o teleporte, e depois enquanto as peças nascem.
    for wait in [0, 70] {
        r.ticks(wait);
        assert!(matches!(r.engine.hud.job, Some(Job::Build(..))));
        assert_eq!(r.ask(Command::BecomeRandom, 1), ["Ainda estou montando a outra cena"], "{wait}");
        assert_eq!(r.ask(Command::Studio, 1).len(), 1);
        assert!(!r.engine.studio.on());
    }
    assert!(r.ticks(400).iter().any(|n| n.starts_with("Cena pronta")));
}
