//! O motor contra um jogo de mentira: cada opção liga, desliga e desfaz; nada disso prova o jogo real.

mod falso;

use std::collections::BTreeSet;
use std::sync::Arc;

use falso::*;
use maresia::data::{REGIONS, WEAPONS};
use maresia::engine::money;
use maresia::fly::Motion;
use maresia::game::{Game, id};
use maresia::menu::*;

fn every_page() -> Vec<Page> {
    let mut pages = vec![Page::Root];
    let mut i = 0;
    while i < pages.len() {
        for item in pages[i].items() {
            if let Kind::Link(p) = item.kind { pages.push(p) }
        }
        i += 1;
    }
    pages
}

#[test]
fn every_page_has_items_and_the_lists_are_whole() {
    let pages = every_page();
    assert!(pages.iter().all(|p| !p.items().is_empty() && !p.title().is_empty()));
    assert!(WEAPONS.len() > 90);
    assert_eq!(REGIONS.iter().flat_map(|r| &r.groups).map(|g| g.places.len()).sum::<usize>(), 1319);
    let cars = pages.iter().flat_map(|p| p.items()).filter(|i| matches!(i.kind, Kind::Run(Command::Spawn(_)))).count();
    assert_eq!(cars, pengvin_mod::vehicles::VEHICLES.len());
}

#[test]
fn turning_everything_off_puts_the_game_back() {
    let mut r = Run::new();
    r.api.in_car.set(true);
    r.menu.toggles = [true; TOGGLES];
    r.menu.toggles[Toggle::Fly as usize] = false;
    r.menu.choices = [1; CHOICES];
    r.ticks(130);
    assert_eq!(r.api.last(id::INVINCIBLE).unwrap()[2], 1);
    r.ask(Command::AllOff, 16);
    for t in Toggle::ALL.iter().filter(|t| t.is_taste()) { r.menu.toggles[*t as usize] = false }
    r.ticks(2);
    let one = 1.0f32.to_bits() as u64;
    for (what, native, value) in [
        ("dano", id::CAN_BE_DAMAGED, 1), ("cair", id::CAN_RAGDOLL, 1), ("visível", id::VISIBLE, 1),
        ("pente", id::INFINITE_CLIP, 0), ("carro", id::INVINCIBLE, 0), ("pneu", id::TYRES_BURST, 1),
        ("tanque", id::MIN_FUEL, 0), ("motor", id::POWER, one), ("velocidade", id::TOP_SPEED, 0),
    ] {
        assert_eq!(r.api.last(native).unwrap()[2], value, "{what}");
    }
    assert_eq!(r.api.last(id::MAX_WANTED).unwrap(), [5]);
    assert_eq!(r.api.last(id::RANDOM_COPS).unwrap(), [1]);
    assert_eq!(r.api.last(id::PAUSE_CLOCK).unwrap(), [0, 0]);
    assert_eq!(r.api.last(id::TIME_SCALE).unwrap(), [one]);
    assert_eq!(r.api.last(id::GRAVITY).unwrap(), [0]);
    assert_eq!(r.api.last(id::CAR_GRAVITY).unwrap()[2], 1);
    assert_eq!(r.api.last(id::WIND).unwrap(), [(-1.0f32).to_bits() as u64]);
    assert_eq!(r.api.run.get(), 1.0);
    // Depois de desligado, nenhuma escrita continua.
    r.ticks(5);
    r.api.calls.borrow_mut().clear();
    r.ticks(60);
    let left: BTreeSet<u64> = r.api.calls.borrow().iter().map(|c| c.0).collect();
    assert_eq!(left, BTreeSet::from([id::PLAYER_PED]));
}

#[test]
fn switched_off_while_loading_is_still_undone() {
    let mut r = Run::new();
    r.menu.choices[Choice::Speed as usize] = 3;
    r.menu.toggles[Toggle::FreezeClock as usize] = true;
    r.ticks(5);
    r.frame += 1;
    r.engine.tick(&Game(&r.api), r.frame, 0.016, false, [false; TOGGLES], [0; CHOICES], vec![]);
    r.menu.all_off();
    r.ticks(70);
    assert_eq!(r.api.last(id::TIME_SCALE).unwrap(), [1.0f32.to_bits() as u64]);
    assert_eq!(r.api.last(id::PAUSE_CLOCK).unwrap(), [0, 0]);
}

#[test]
fn every_command_answers_with_and_without_the_natives() {
    for missing in [false, true] {
        for in_car in [false, true] {
            for page in every_page() {
                let items = page.items();
                // Nas listas longas, uma basta: o caminho é o mesmo.
                let lists = matches!(page, Page::GunList(_) | Page::CarList(_) | Page::Places(..));
                for item in items.iter().take(if lists { 1 } else { usize::MAX }) {
                    if let Kind::Run(c) = item.kind {
                        let mut r = Run::new();
                        r.api.in_car.set(in_car);
                        r.api.missing.set(missing);
                        let notes = r.ask(c, 2);
                        assert!(!notes.is_empty() && notes.iter().all(|n| !n.is_empty()), "{c:?}");
                        for n in &notes {
                            // A história e a carteira falsas têm respostas próprias.
                            let fake = matches!(c, Command::Story(_)) || n == "cheia";
                            assert!(fake || maresia::idioma::english(n).is_some(), "sem inglês: {n}");
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn teleport_on_foot_and_by_car_lands_and_gives_damage_back() {
    let mut r = Run::new();
    let notes = r.ask(Command::Waypoint, 200);
    assert!(notes.iter().any(|n| n.starts_with("Chegou")), "{notes:?}");
    assert!((r.api.at.get()[2] - 7.942).abs() < 0.01);

    let mut r = Run::new();
    r.api.in_car.set(true);
    let notes = r.ask(Command::Waypoint, 200);
    assert!(notes.iter().any(|n| n.starts_with("Chegou")), "{notes:?}");
    assert_eq!(r.api.last(id::FREEZE).unwrap(), [CAR[0], CAR[1], 0]);
}

#[test]
fn teleport_without_ground_brings_the_player_home() {
    let mut r = Run::new();
    r.api.ground.set(false);
    let notes = r.ask(Command::Waypoint, 2000);
    assert!(notes.iter().any(|n| n.contains("te trouxe de volta")), "{notes:?}");
    assert_eq!(r.api.at.get()[..2], [10.0, 20.0]);
    assert_eq!(r.api.last(id::FREEZE).unwrap()[2], 0, "não fica parado no ar");
}

#[test]
fn a_weapon_is_asked_held_released_and_put_in_hand() {
    let mut r = Run::new();
    let w = &WEAPONS[0];
    r.ask(Command::GiveWeapon(w.hash, w.name), 3);
    let args = r.api.last(id::GIVE_ITEM).unwrap();
    assert_eq!((args[4], args[9], args.len()), (u64::from(w.hash), 103, 10));
    r.ticks(20);
    assert_eq!(*r.api.internal.borrow(), [0x381_A110], "tarefa rodando não é solta");
    r.api.poke(0x30_0010, 5 << 16);
    r.ticks(1);
    assert_eq!(*r.api.internal.borrow(), [0x381_A110, 0x205_D410]);
    r.api.carried.set(true);
    let notes = r.ticks(2);
    assert!(notes.iter().any(|n| n.ends_with("na mão")), "{notes:?}");
    assert_eq!(r.api.last(id::SET_AMMO).unwrap(), [ME[0], ME[1], 0xABCD, 250, 0]);
}

#[test]
fn shots_and_shockwave_reach_the_target() {
    let mut r = Run::new();
    r.api.shooting.set(true);
    r.menu.toggles[Toggle::OneHit as usize] = true;
    r.menu.toggles[Toggle::Explosive as usize] = true;
    r.ticks(3);
    assert_eq!(r.api.last(id::SET_HEALTH).unwrap(), [NEAR[0], NEAR[1], 0, ME[0], ME[1], 0, 0]);
    assert_eq!(r.api.last(id::EXPLOSION).unwrap()[..2], v([10.0, 80.0, 5.0]));
    let notes = r.ask(Command::Shockwave, 1);
    assert_eq!(notes, ["1 pelos ares"]);
    assert_eq!(r.api.last(id::FORCE).unwrap().len(), 13);
}

#[test]
fn super_jump_lifts_protects_the_fall_and_lets_go() {
    let mut r = Run::new();
    r.menu.choices[Choice::Jump as usize] = 2;
    r.ticks(5);
    assert!(r.api.last(id::SET_VELOCITY).is_none());
    r.api.jumping.set(true);
    r.ticks(2);
    r.api.air.set(true);
    r.ticks(20);
    let up = f32::from_bits(r.api.last(id::SET_VELOCITY).unwrap()[3] as u32);
    assert!((up - (2.0f32 * 9.81 * 6.0).sqrt()).abs() < 0.01);
    assert_eq!(r.api.last(id::INVINCIBLE).unwrap()[2], 1);
    (r.api.jumping.set(false), r.api.air.set(false));
    r.ticks(20);
    assert_eq!(r.api.last(id::INVINCIBLE).unwrap()[2], 1, "ainda protegido ao pousar");
    r.ticks(60);
    assert_eq!(r.api.last(id::INVINCIBLE).unwrap()[2], 0);
    assert_eq!(r.api.last(id::CAN_RAGDOLL).unwrap()[2], 1);
}

#[test]
fn spawn_payload_and_answer() {
    let mut r = Run::new();
    let car = &pengvin_mod::vehicles::VEHICLES[0];
    r.ask(Command::Spawn(car), 1);
    assert_eq!(r.api.spawns.borrow()[0], format!("{:#x} 10 26 5 0", car.key));
    assert!(r.engine.spawn_result("ok").unwrap().contains(car.name));
    assert!(r.engine.spawn_result("ok").is_none());
}

fn spawned(tracker: u32, stuck: bool) -> Run {
    let mut r = Run::new();
    r.api.tracker.set(tracker);
    r.api.stuck.set(stuck);
    // Versões possíveis: uma com rastreador e uma limpa.
    r.api.poke(0x12_0010, 2);
    r.api.poke(0x12_0028, 0x003B_3671 | (0xF47239B4 << 32));
    r.ask(Command::Spawn(&pengvin_mod::vehicles::VEHICLES[0]), 1);
    r.api.parked.set(true);
    r.engine.spawn_result("ok");
    r
}

#[test]
fn a_spawned_car_loses_its_tracker_even_if_the_game_puts_it_back() {
    for item in maresia::rastreador::ITEMS {
        let mut r = spawned(item, false);
        r.ticks(20);
        assert_eq!(r.api.tracker.get(), 0);
        assert_eq!(r.api.last(id::PART_REMOVE).unwrap()[..2], PARKED);
        r.api.tracker.set(item);
        r.ticks(700);
        assert_eq!(r.api.tracker.get(), 0, "tira de novo");
        assert!(r.api.last(id::PRESET_APPLY).is_none());
    }
}

#[test]
fn a_stuck_tracker_goes_with_a_clean_version() {
    let mut r = spawned(maresia::rastreador::ITEMS[1], true);
    let notes = r.ticks(700);
    assert_eq!(r.api.last(id::PRESET_APPLY).unwrap(), [PARKED[0], PARKED[1], 0xF472_39B4]);
    assert_eq!(r.api.tracker.get(), 0);
    assert!(notes.is_empty(), "{notes:?}");
}

#[test]
fn the_menu_cleans_your_car_without_changing_it() {
    let mut r = Run::new();
    r.api.in_car.set(true);
    assert_eq!(r.ask(Command::Untrack, 1), ["Este veículo está sem rastreador"]);
    r.api.tracker.set(maresia::rastreador::ITEMS[2]);
    assert_eq!(r.ask(Command::Untrack, 30), ["Rastreador tirado"]);
    r.api.tracker.set(maresia::rastreador::ITEMS[2]);
    r.api.stuck.set(true);
    assert_eq!(r.ask(Command::Untrack, 800), ["O jogo não deixou tirar o rastreador"]);
    assert!(r.api.last(id::PRESET_APPLY).is_none());
}

/// Lista cada função chamada e quantos argumentos recebeu, para conferir com a tabela do jogo.
#[test]
fn calls_for_the_signature_check() {
    let mut seen = BTreeSet::new();
    for in_car in [false, true] {
        let mut r = Run::new();
        r.api.in_car.set(in_car);
        r.api.shooting.set(true);
        r.api.carried.set(true);
        r.menu.toggles = [true; TOGGLES];
        r.menu.choices = [1; CHOICES];
        r.ticks(320);
        r.menu.toggles[Toggle::Fly as usize] = false;
        r.ticks(5);
        r.menu.all_off();
        for page in every_page() {
            let lists = matches!(page, Page::GunList(_) | Page::CarList(_) | Page::Places(..));
            for item in page.items().iter().take(if lists { 1 } else { usize::MAX }) {
                if let Kind::Run(c) = item.kind {
                    r.api.gone.set(false);
                    r.ask(c, 20);
                }
            }
        }
        // Um guarda-costas, com e sem carro, brigando e seguindo.
        r.api.gone.set(false);
        r.menu.choices[Choice::Stars as usize] = 5;
        r.ask(Command::RaiseWanted, 1);
        r.api.poke(0x30_0010, 0);
        r.ask(Command::Hire, 3);
        r.api.poke(0x30_0028, GUARD[0]);
        r.api.poke(0x30_0030, GUARD[1]);
        r.api.poke(0x30_0010, 5 << 16);
        r.ticks(40);
        for (car, foe) in [(!in_car, false), (false, true), (false, false)] {
            r.api.in_car.set(car);
            r.api.hostile.set(foe);
            r.ticks(40);
        }
        r.ask(Command::Riot, 1);
        r.ask(Command::Dismiss, 1);
        r.ask(Command::Reveal, 1);
        r.ask(Command::Reveal, 400);
        r.api.carried.set(false);
        r.ask(Command::GiveWeapon(1, "x"), 5);
        seen.extend(r.api.calls.borrow().iter().map(|c| (c.0, c.1.len())));
    }
    if let Ok(path) = std::env::var("MARESIA_CALLS") {
        let text: String = seen.iter().map(|(h, n)| format!("{h:016X} {n}\n")).collect();
        std::fs::write(path, text).unwrap();
    }
}

#[test]
fn money_goes_to_the_wallet_and_the_bank() {
    let mut r = Run::new();
    assert_eq!(r.ask(Command::Cash(5_000), 1), ["Carteira: $5.000"]);
    assert_eq!(r.ask(Command::Bank(1_000_000), 1), ["Depositado: $1.000.000"]);
    let notes = r.ask(Command::Bank(999_999_999), 1);
    assert_eq!(notes, ["Depositado $5.000.000: foi até o limite"]);
    r.menu.toggles[Toggle::FullWallet as usize] = true;
    r.ticks(121);
    assert_eq!(r.api.wallet.get(), 20_000);
    assert_eq!([money(0), money(999), money(-1_000)], ["$0", "$999", "-$1.000"]);
}

#[test]
fn flying_freezes_and_gives_the_body_back() {
    let mut r = Run::new();
    r.menu.toggles[Toggle::Fly as usize] = true;
    r.ticks(3);
    assert!(r.engine.fly.on_foot());
    assert_eq!(r.api.last(id::FREEZE).unwrap()[2], 1);
    assert_eq!(r.api.last(id::NO_COLLISION).unwrap()[2], 0);
    // Entrou num veículo voando: o corpo volta e o veículo voa.
    r.api.in_car.set(true);
    r.engine.fly.steer(1, Motion { forward: 1.0, ..Motion::default() });
    r.ticks(2);
    assert!(!r.engine.fly.on_foot());
    assert_eq!(r.api.last(id::FREEZE).unwrap(), [ME[0], ME[1], 0]);
    assert_eq!(r.api.last(id::CAR_GRAVITY).unwrap(), [CAR[0], CAR[1], 0]);
    r.menu.toggles[Toggle::Fly as usize] = false;
    r.ticks(2);
    assert_eq!(r.api.last(id::CAR_GRAVITY).unwrap()[2], 1);
    assert_eq!(r.api.last(id::NO_COLLISION).unwrap()[2], 1);
    assert_eq!(r.api.last(id::INVINCIBLE).unwrap()[2], 1, "protegido até pousar");
    let v = maresia::fly::velocity(Motion { forward: 1.0, up: 1.0, ..Motion::default() }, [0.0, 1.0, 0.0], 1.0);
    assert!((v[1].hypot(v[2]) - 20.0).abs() < 0.01, "na diagonal não vai mais rápido");
}

#[test]
fn autopilot_follows_the_route_and_gives_the_wheel_back() {
    let mut r = Run::new();
    r.api.in_car.set(true);
    r.ask(Command::DriveTo, 2);
    let a = r.api.last(id::DRIVE).unwrap();
    assert_eq!((a.len(), a[5], a[6]), (7, 786_603 | 0x400_0000, 1));
    r.engine.takeover = true;
    r.ticks(1);
    assert!(r.api.last(id::STOP_TASKS).is_none(), "o botão que ligou não desliga");
    std::thread::sleep(std::time::Duration::from_millis(1600));
    r.engine.takeover = true;
    assert_eq!(r.ticks(1), ["O volante é seu"]);
    assert_eq!(r.api.last(id::STOP_TASKS).unwrap(), [ME[0], ME[1], 0, 0]);
    r.ask(Command::DriveTo, 1);
    r.api.at.set([505.0, 600.0, 0.0]);
    assert_eq!(r.ticks(20), ["Chegamos"]);
}

#[test]
fn paint_finds_the_closest_ink() {
    let mut r = Run::new();
    r.api.in_car.set(true);
    let red = maresia::paint::COLOURS.iter().position(|c| c.0 == "Vermelho").unwrap();
    let notes = r.ask(Command::Paint(red), 6);
    assert!(notes.contains(&"Pintado: Vermelho".to_string()), "{notes:?}");
    assert_eq!(r.api.last(id::PART_FIT).unwrap(), [CAR[0], CAR[1], 0xAAA1, 0]);
    let blue = maresia::paint::COLOURS.iter().position(|c| c.0 == "Azul").unwrap();
    r.ask(Command::Paint(blue), 2);
    assert_eq!(r.api.last(id::PART_FIT).unwrap()[2], 0xAAA2);
}

#[test]
fn a_bodyguard_is_made_armed_and_sent_after_attackers() {
    let mut r = Run::new();
    r.ask(Command::Hire, 3);
    let a = r.api.last(id::CREATE_PED).unwrap();
    assert_eq!((a.len(), a[13]), (14, 104));
    r.api.poke(0x30_0028, GUARD[0]);
    r.api.poke(0x30_0030, GUARD[1]);
    r.api.poke(0x30_0010, 5 << 16);
    assert_eq!(r.ticks(2), ["Guarda-costas pronto (1 de 4)"]);
    assert_eq!(r.api.last(id::VISIBLE).unwrap(), [GUARD[0], GUARD[1], 1]);
    assert_eq!(r.api.last(id::SET_SIDE).unwrap()[2], 0x77);
    r.api.hostile.set(true);
    r.ticks(31);
    assert_eq!(r.api.last(id::FIGHT).unwrap()[..4], [GUARD[0], GUARD[1], NEAR[0], NEAR[1]]);
}

#[test]
fn revealing_the_map_needs_a_second_press() {
    let mut r = Run::new();
    assert!(r.ask(Command::Reveal, 1)[0].contains("de novo"));
    assert!(r.api.last(id::REVEAL).is_none());
    r.ask(Command::Reveal, 1);
    assert!(r.api.last(id::REVEAL).is_some());
}

/// A lista de veículos do PengVIn traz nome e chave: serve de prova para a conta.
#[test]
fn model_keys_match_the_known_vehicles() {
    for v in pengvin_mod::vehicles::VEHICLES {
        assert_eq!(maresia::game::model_key(v.model), v.key, "{}", v.model);
    }
}

fn studio(name: &str) -> (Run, std::path::PathBuf) {
    let folder = std::env::temp_dir().join(format!("maresia-fotos-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let mut r = Run::new();
    r.engine.studio = maresia::estudio::Studio::new(folder.clone(), folder.join("nenhuma"), Arc::default());
    (r, folder)
}

/// Cria, fotografa, apaga, passa para o próximo; e parar devolve a câmera e o jogador.
#[test]
fn the_studio_photographs_and_gives_everything_back() {
    let (mut r, folder) = studio("boa");
    r.menu.open = true;
    let said = r.ask(Command::Studio, 2);
    assert!(!r.menu.open && said[0].starts_with("Estúdio aberto"), "{said:?}");
    assert!(said.iter().all(|t| maresia::idioma::english(t).is_some()));
    for n in 1..=3 {
        assert_eq!(r.api.spawns.borrow().len(), n);
        assert_eq!(r.api.last(id::RENDER_CAMS).unwrap()[0], 1);
        r.api.parked.set(true);
        assert!(r.engine.spawn_result("ok").is_none());
        r.ticks(200);
        assert!(!r.api.parked.get(), "apagou o carro");
    }
    assert_eq!(r.api.last(id::VISIBLE).unwrap()[2], 0, "você fica fora da foto");
    r.engine.studio.stop();
    let said = r.ticks(3);
    assert_eq!(said, ["Estúdio fechado: 3 fotos novas"]);
    assert_eq!(r.api.last(id::RENDER_CAMS).unwrap()[0], 0);
    assert_eq!(r.api.last(id::FREEZE).unwrap(), [ME[0], ME[1], 0]);
    assert_eq!(r.api.last(id::VISIBLE).unwrap()[2], 1);
    assert_eq!(r.api.last(id::PAUSE_CLOCK).unwrap()[0], 0);
    assert_eq!(r.api.last(id::SET_CLOCK).unwrap()[0], 14);
    drop(r);
    let photos: Vec<_> = std::fs::read_dir(&folder).unwrap().map(|f| f.unwrap().path()).collect();
    assert_eq!(photos.len(), 3);
    let (w, h, px) = {
        let mut f = maresia::estudio::open(&photos[0]).unwrap();
        maresia::estudio::round(&mut f, 0.045);
        f
    };
    assert_eq!((w, h, px[3]), (400, 225, 0), "canto redondo");
    let mid = (112 * 400 + 200) * 4;
    assert!(px[mid].abs_diff(120) < 4 && px[mid + 1].abs_diff(60) < 4 && px[mid + 3] == 255);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn the_studio_gives_up_and_survives_loading() {
    let (mut r, folder) = studio("ruim");
    r.api.dark.set(true);
    r.ask(Command::Studio, 2);
    let mut said = Vec::new();
    for _ in 0..12 {
        r.api.parked.set(true);
        r.engine.spawn_result("ok");
        said.extend(r.ticks(900));
    }
    assert!(said.iter().any(|t| t.starts_with("O estúdio parou")), "{said:?}");
    assert!(!r.engine.studio.on());
    // Carregando no meio: a câmera volta quando o jogador voltar.
    r.ask(Command::Studio, 2);
    r.frame += 1;
    let (t, c, q) = maresia::engine::take(&mut r.menu);
    r.engine.tick(&Game(&r.api), r.frame, 0.016, false, t, c, q);
    assert!(!r.engine.studio.on());
    r.ticks(80);
    assert_eq!(r.api.last(id::RENDER_CAMS).unwrap()[0], 0);
    assert_eq!(r.api.last(id::FREEZE).unwrap()[2], 0);
    let _ = std::fs::remove_dir_all(folder);
}
