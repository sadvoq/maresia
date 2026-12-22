//! O Maresia inteiro rodando pela ponte do Windows, com um ViceHook de mentira.
mod falso;

use std::sync::atomic::Ordering::SeqCst;

use falso::*;
use maresia::game::id;
use pengvin_mod::vehicles::VEHICLES;

fn key(vk: u32) {
    KEYS.lock().unwrap().push(vk);
    frames(3);
}

#[test]
fn the_whole_mod_runs_through_vicehook() {
    let dir = home("ponte");
    maresia_windows::attach(std::ptr::null_mut());
    wait("o menu ligar", || TICKS.load(SeqCst) > 5);
    // O gancho da corrida, com os bytes conferidos.
    assert_eq!(*HOOKS.lock().unwrap(), [(0x444_7040, vec![0x41, 0x57, 0x41, 0x56, 0x41, 0x55])]);
    wait("o aviso de pronto", || DRAWS.load(SeqCst) > 0);

    // RB + setinha direita abre; o jogo deixa de ver o direcional.
    PAD.store(0x0200, SeqCst);
    frames(3);
    PAD.store(0x0208, SeqCst);
    frames(3);
    PAD.store(0, SeqCst);
    wait("o menu na tela", || TEXTURE.lock().unwrap().1 > 800);
    frames(150);
    assert!(PAD_BLOCKS.load(SeqCst) > 20);
    let place = *PLACE.lock().unwrap();
    let (w, h, px) = TEXTURE.lock().unwrap().clone();
    assert!((place[2] * 1920.0 - w as f32).abs() < 0.1 && (place[3] * 1080.0 - h as f32).abs() < 0.1, "{place:?} {w}x{h}");
    assert!(px.iter().any(|p| p >> 24 == 255));
    if let Ok(to) = std::env::var("MARESIA_PREVIEW") {
        image::RgbaImage::from_fn(w as u32, h as u32, |x, y| {
            let [b, g, r, a] = px[(y as i32 * w + x as i32) as usize].to_le_bytes();
            image::Rgba([r, g, b, a])
        }).save(format!("{to}/windows.png")).unwrap();
    }

    // As teclas do menu ficam presas enquanto ele está aberto.
    KEY_BLOCKS.lock().unwrap().clear();
    frames(3);
    assert!(KEY_BLOCKS.lock().unwrap().contains(&0x26));

    // Veículos > Criar veículo > primeira categoria > primeiro.
    (0..5).for_each(|_| key(0x28));
    (0..4).for_each(|_| key(0x0D));
    wait("o carro", || !SPAWNS.lock().unwrap().is_empty());
    let (model, at, heading) = SPAWNS.lock().unwrap()[0];
    assert!(VEHICLES.iter().any(|v| v.key == model), "{model:#x}");
    assert!((at[0] - 10.0).hypot(at[1] - 20.0) < 30.0 && heading.is_finite());
    let called = |hash: u64, args: &[u64]| CALLS.lock().unwrap().iter().any(|c| c.0 == hash && c.1.starts_with(args));
    assert!(called(id::LOAD_MODEL, &[model]));
    wait("o carro aparecer", || called(id::VISIBLE, &[0x61, 0x62, 1]));

    // F6 fecha: some da tela e solta as teclas.
    key(0x75);
    frames(150);
    KEY_BLOCKS.lock().unwrap().clear();
    wait("o aviso sair", || { let n = DRAWS.load(SeqCst); frames(5); n == DRAWS.load(SeqCst) });
    assert!(KEY_BLOCKS.lock().unwrap().is_empty());

    // Sai sem deixar nada rodando, e as opções ficam guardadas, em inglês como o Windows.
    unsafe { maresia_windows::unload() };
    let saved = std::fs::read_to_string(dir.join("Maresia/opcoes.txt"));
    let draws = DRAWS.load(SeqCst);
    frames(20);
    assert_eq!(draws, DRAWS.load(SeqCst));
    OVER.store(true, SeqCst);
    assert!(LOGS.lock().unwrap().iter().all(|l| !l.contains("panic")), "{:?}", LOGS.lock().unwrap());
    assert_eq!(std::env::var("LANG").unwrap(), "en_US");
    println!("opções: {saved:?}");
    let _ = std::fs::remove_dir_all(dir);
}
