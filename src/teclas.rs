//! O teclado visto pelo menu. As letras só são do menu na busca: com ele aberto dá para andar.

use std::time::Duration;

use pengvin_mod::input::*;

use crate::atalhos::Press;
use crate::menu::{Menu, Nav};

/// Quanto cada repetição da tecla vale como tempo apertado.
const EACH: u64 = 60;

/// Devolve se a tecla é do menu agora; o jogo não a vê. Soltar (`down` falso) só responde isso.
pub fn press(menu: &mut Menu, vk: u8, down: bool, repeats: u16) -> bool {
    // Botões do controle que o PengVIn manda como tecla.
    if (VK_GAMEPAD_A..=VK_GAMEPAD_RIGHT_THUMBSTICK_BUTTON).contains(&vk) {
        return false;
    }
    let fresh = down && repeats == 0;
    menu.settle();
    if menu.waiting().is_some() {
        if fresh {
            menu.got(Press::Key(vk));
        }
        return true;
    }
    // Escrevendo na busca, uma letra é só uma letra.
    let letter = matches!(vk, VK_SPACE | VK_0..=VK_9 | VK_A..=VK_Z | VK_NUMPAD0..=VK_NUMPAD9);
    if vk != 0 && vk == menu.mine.open_key && !(letter && menu.is_typing()) {
        if fresh {
            menu.open = !menu.open;
        }
        return true;
    }
    if !menu.open {
        return menu.key_shortcut(vk, fresh);
    }
    let nav = match vk {
        VK_UP => Nav::Up,
        VK_DOWN => Nav::Down,
        VK_LEFT => Nav::Left,
        VK_RIGHT => Nav::Right,
        VK_RETURN => Nav::Enter,
        VK_BACK => {
            if down && !(menu.is_typing() && !menu.wrote().is_empty()) {
                if fresh {
                    menu.nav(Nav::Back);
                }
            } else if down {
                menu.write('\u{8}');
            }
            return true;
        }
        VK_PRIOR => Nav::PrevTab,
        VK_NEXT => Nav::NextTab,
        VK_DELETE | VK_HOME | VK_END => {
            match vk {
                _ if !fresh => {}
                VK_DELETE => menu.extra(),
                VK_HOME => menu.favorite(),
                _ => menu.bind_here(),
            }
            return true;
        }
        VK_SPACE | VK_0..=VK_9 | VK_A..=VK_Z | VK_NUMPAD0..=VK_NUMPAD9 if menu.is_typing() => {
            let c = if vk >= VK_NUMPAD0 { vk - VK_NUMPAD0 + b'0' } else { vk };
            if down {
                menu.write(char::from(c));
            }
            return true;
        }
        _ => return menu.key_shortcut(vk, fresh),
    };
    if fresh {
        menu.nav(nav);
    } else if down && matches!(nav, Nav::Up | Nav::Down | Nav::Left | Nav::Right) {
        menu.held(nav, Duration::from_millis(EACH * u64::from(repeats)));
    }
    true
}
