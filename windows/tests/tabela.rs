//! As partes da tabela que o menu não mostra: o script atual, a memória e a foto.
mod falso;

use std::sync::atomic::Ordering::SeqCst;

use falso::*;
use pengvin_mod::Host;

#[test]
fn an_unknown_game_is_left_alone() {
    let dir = home("versao");
    VERSION.store(1, SeqCst);
    maresia_windows::attach(std::ptr::null_mut());
    wait("a recusa", || LOGS.lock().unwrap().iter().any(|l| l.contains("Não vou ligar")));
    frames(20);
    assert!(HOOKS.lock().unwrap().is_empty() && CALLS.lock().unwrap().is_empty());
    VERSION.store(maresia::game::BUILD, SeqCst);

    let table = maresia_windows::table::build(&dir, &dir);
    let host = unsafe { Host::from_raw(table) }.unwrap();
    // O script certo é o que tem a classe dentro do jogo, em qualquer número de bloco.
    assert_eq!(host.natives().script_thread(), world().script);
    let mem = host.memory();
    assert!(!mem.read(0x1234, &mut [0; 4]) && !mem.read(0x7000_0000_0000, &mut [0; 4]));
    assert!(mem.is_readable(world().base, 9000));
    extern "win64" fn sum(a: u64, b: u64, c: u64, d: u64, e: u64) -> u64 { a + b * 10 + c * 100 + d * 1000 + e * 10000 }
    assert_eq!(unsafe { mem.call_win64(sum as *const () as usize, &[1, 2, 3, 4, 5]) }, Ok(54321));
    assert!(!host.events().emit("pengvin:spawn_vehicle", "0x12 1 2 nan 4", 0));

    // A foto: o recorte do meio, mesmo com a imagem maior que a janela. Aqui a janela é 1920x1080.
    let gpu = host.gpu_ext();
    assert!(gpu.card_grab_take_cropped().is_none());
    gpu.card_grab_request_cropped(3, None);
    let (seq, w, h, _, px) = gpu.card_grab_take_cropped().unwrap();
    assert_eq!((seq, w, h, px.len()), (3, 3840, 2160, 3840 * 2160 * 4));
    assert!(px[..4] == [255, 0, 0, 255] && px[px.len() - 4..] == [0, 0, 255, 255]);
    assert!(!dir.join("captura.png").exists());
    let _ = std::fs::remove_dir_all(dir);
    OVER.store(true, SeqCst);
}

#[test]
fn an_open_file_names_the_games_folder() {
    use maresia_windows::pasta::{places, root};
    let is = |file: &str, want: Option<&str>| assert_eq!(root(file), want.map(Into::into), "{file}");
    is(r"\\?\D:\Jogos\GTA\data\ttdb\ui\x.ttpf", Some(r"D:\Jogos\GTA"));
    is(r"\\?\D:\Jogos\GTA\pack\a\Data\b.rpf", Some(r"D:\Jogos\GTA\pack\a"));
    is(r"\\?\UNC\casa\jogos\gta.exe", Some(r"\\casa\jogos"));
    is(r"C:\Windows\System32\a.dll", None);
    is("sem pasta", None);
    assert!(places().iter().any(|p| p.to_string_lossy().ends_with(r"\pack\x")));
}
