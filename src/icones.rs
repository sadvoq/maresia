//! Os ícones do menu e quem usa cada um.
//!
//! Para dar ícone a uma opção nova, basta uma linha em `NAMES` com o rótulo em português. Sem ela, o
//! ícone sai de uma palavra do rótulo (`WORDS`) ou, em último caso, do tipo da linha.

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

use crate::menu::{Command, Item, Kind, Own, Page};

pub type Point = (f32, f32);

/// Cada desenho fica num quadro de 24 por 24, só com traços:
/// `p` linha, `z` linha fechada, `c x y raio`, `o x y rx ry de até` (graus, relógio, a partir da direita), `d` ponto.
macro_rules! icons {
    ($($name:ident $art:literal)*) => {
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
        pub enum Icon { $($name),* }
        impl Icon {
            #[cfg(test)]
            const ALL: &[Self] = &[$(Self::$name),*];
            const fn art(self) -> &'static str {
                match self { $(Self::$name => $art),* }
            }
        }
    };
}

icons! {
    // Categorias.
    Cash "o 4.5 8 2 2 180 270 + o 19.5 8 2 2 270 360 + o 19.5 16 2 2 0 90 + o 4.5 16 2 2 90 180 + p 2.5 8; c 12 12 2.6; d 6.2 12; d 17.8 12"
    Person "c 12 7.5 4; o 12 21 7.5 6.5 180 360"
    Dumbbell "p 7.5 12 16.5 12; p 7 6.5 7 17.5; p 17 6.5 17 17.5; p 3.2 9.3 3.2 14.7; p 20.8 9.3 20.8 14.7"
    Star "z 12 3 14.7 9.1 21.3 9.8 16.3 14.2 17.8 20.7 12 17.3 6.2 20.7 7.7 14.2 2.7 9.8 9.3 9.1"
    Aim "c 12 12 7.2; p 12 2 12 7.6; p 12 16.4 12 22; p 2 12 7.6 12; p 16.4 12 22 12"
    Car "p 4.9 17 2.4 17 2.4 12.8 4.6 11.5 7.6 6.6 15.4 6.6 18.8 11.5 21.6 12.8 21.6 17 19.5 17; p 9.8 17 14.6 17; p 4.6 11.5 18.8 11.5; p 11.6 6.6 11.6 11.5; c 7.3 17.2 2.3; c 17.1 17.2 2.3"
    Guard "z 12 2.2 16 4.4 20.2 5.2 20 12 18.4 16.2 15.6 19.4 12 21.8 8.4 19.4 5.6 16.2 4 12 3.8 5.2 8 4.4; p 8.7 11.9 11.1 14.3 15.5 9.4"
    Pin "o 12 9.6 7.4 7.4 150 390 + p 12 22 + p 5.6 13.3; c 12 9.6 2.5"
    Globe "c 12 12 9.4; p 2.6 12 21.4 12; o 12 12 4.2 9.4 0 360"
    Bolt "z 13.4 2.2 3.8 13.8 11.2 13.8 10.4 21.8 20.2 10.2 12.6 10.2"
    Sliders "p 2.5 5.5 12.7 5.5; c 15.2 5.5 2.4; p 17.7 5.5 21.5 5.5; p 2.5 12 5.3 12; c 7.8 12 2.4; p 10.3 12 21.5 12; p 2.5 18.5 10.7 18.5; c 13.2 18.5 2.4; p 15.7 18.5 21.5 18.5"
    Power "o 12 13 8.6 8.6 -50 230; p 12 2.4 12 11.6"
    // Do próprio menu.
    Right "p 9 5.5 15.5 12 9 18.5"
    Left "p 15 5.5 8.5 12 15 18.5"
    Info "c 12 12 9.4; p 12 11.2 12 16.6; d 12 7.4"
    Bell "z 6 9.5 6.8 6.4 9 4 12 3 15 4 17.2 6.4 18 9.5 18.4 13.6 20.6 17 3.4 17 5.6 13.6; o 12 19.4 2.2 2 0 180"
    Clock "c 12 12 9.4; p 12 6.4 12 12 15.8 14.2"
    Enter "p 19.5 5 19.5 13.5 5 13.5; p 9.6 8.8 4.8 13.5 9.6 18.2"
    Check "p 4.8 12.6 9.8 17.6 19.4 6.8"
    Cross "p 6 6 18 18; p 18 6 6 18"
    Warn "z 12 3.4 21.6 20 2.4 20; p 12 9.6 12 14; d 12 17"
    Pad "z 9 3 15 3 15 9 21 9 21 15 15 15 15 21 9 21 9 15 3 15 3 9 9 9; d 5.8 12; d 18.2 12"
    Dot "c 12 12 1.6; c 12 12 0.6"
    Page "z 5 3 15 3 19 7 19 21 5 21; p 9 11 15 11; p 9 15.5 15 15.5"
    // Corpo e movimento.
    Shield "z 12 2.2 16 4.4 20.2 5.2 20 12 18.4 16.2 15.6 19.4 12 21.8 8.4 19.4 5.6 16.2 4 12 3.8 5.2 8 4.4"
    Heart "o 7.6 8.6 4.8 4.8 150 330 + o 16.4 8.6 4.8 4.8 210 390 + p 12 20.4 + p 3.5 11"
    Pulse "o 7.6 8.6 4.8 4.8 180 330 + o 16.4 8.6 4.8 4.8 210 360; p 2 13 7.5 13 9.8 9.6 13 16.4 15 13 22 13; p 8 17 12 20.6 16 17"
    Vest "z 8 3 9.4 6.4 14.6 6.4 16 3 19 4.4 18.2 9.6 20 12 20 21 4 21 4 12 5.8 9.6 5 4.4; p 4 14.6 20 14.6; p 12 6.4 12 21"
    Wings "z 2.4 11.4 21.4 3 14.6 21 11 13.6; p 21.4 3 11 13.6"
    Gauge "o 12 14 9.4 9.4 160 380; p 12 14 16.6 8.8; d 12 14; d 6.2 12.2; d 9.4 7.6; d 18.6 14.4"
    Run "c 15 4.4 2; p 5 9.4 9 7.2 13.4 8.4 10.8 13.6 14.8 16 13.6 21.4; p 10.6 14.4 8.6 18 3.8 18; p 13.4 8.4 16 11.8 19.8 11.4"
    Wind "p 2.5 9 13 9 + o 13.4 6 3 3 90 -140; p 2.5 13.4 18 13.4 + o 18 16.6 3.2 3.2 -90 140; p 4.5 17.8 11 17.8"
    Focus "o 12 12 10 6.6 180 360; o 12 12 10 6.6 0 180; c 12 12 3"
    Fall "c 5.6 15.6 2; p 9 17.6 14 14 19.6 16.4; p 14 14 12.6 9.6 16.4 7.4; p 3 21 21 21"
    Jump "p 12 17 12 4.2; p 6.6 9.4 12 4 17.4 9.4; p 5 21 19 21"
    Hidden "o 12 12 10 6.6 200 340; o 12 12 10 6.6 20 160; p 4.6 19.6 19.4 4.4"
    Mute "p 3 9.4 7 9.4 12 5 12 19 7 14.6 3 14.6 3 9.4; p 16 9.4 21 14.6; p 21 9.4 16 14.6"
    People "c 9 8 3.6; o 9 20.6 6.8 6 180 360; o 15.6 8 3.6 3.6 -80 80; o 16.4 20.6 5.8 6 -70 0"
    Id "z 2.8 5 21.2 5 21.2 19 2.8 19; c 8.4 10.6 2.2; o 8.4 17 3.6 3 180 360; p 14.4 9.6 18 9.6; p 14.4 14 18 14"
    // Dinheiro.
    Wallet "z 3 7 20 7 20 20 3 20; p 3 7 16.6 3.4 16.6 7; p 20 11 15 11 15 16 20 16"
    Coins "o 9 7 6 2.8 0 360; p 3 7 3 12.6 + o 9 12.6 6 2.8 180 0 + p 15 7; o 15 17.4 6 2.8 0 360; p 21 17.4 21 12.4; o 15 12.4 6 2.8 -70 0; p 9 17.4 9 15.4"
    Bank "z 12 3 21 8.4 3 8.4; p 5.6 11.4 5.6 17; p 12 11.4 12 17; p 18.4 11.4 18.4 17; p 3 20.6 21 20.6"
    Plus "c 12 12 9.4; p 12 7.6 12 16.4; p 7.6 12 16.4 12"
    Minus "c 12 12 9.4; p 7.6 12 16.4 12"
    // Polícia e armas.
    Siren "p 6 17 6 12.4 + o 12 12.4 6 6 180 360 + p 18 17; p 3.4 20.6 20.6 20.6; p 3.4 17 20.6 17; p 12 2 12 3; p 3.8 5.6 4.6 6.4; p 20.2 5.6 19.4 6.4"
    Ban "c 12 12 9.4; p 5.4 5.4 18.6 18.6"
    Badge "z 12 2.4 14.6 4.6 18.6 4 19.4 8 21.6 11.4 19 14.6 18.4 18.6 14.6 19 12 21.8 9.4 19 5.6 18.6 5 14.6 2.4 11.4 4.6 8 5.4 4 9.4 4.6; c 12 11.6 3.2"
    Gun "p 21 6 4 6 3 9.6 7 11.4 5 18.6 9.6 18.6 11 13.4 15 13.4 15.6 10.4 21 10.4 21 6; p 12 13.4 12.4 10.4"
    Rifle "p 2 14.4 2 10 7 9 14 9 22 9; p 2 14.4 7 12.4 9 12.4 8 17 11 17 12.4 12.4 17 12.4 17 9; p 9.4 9 10 6 14.4 6 14.8 9"
    Sniper "p 2 16 2 12 8 11 22 11; p 2 16 8 14 14 14 14 11; p 7 7.4 14.6 7.4; p 9 7.4 9 11; p 12.8 7.4 12.8 11; p 17 11 15.4 17"
    Rocket "z 3 10 15 10 15 15 3 15; p 15 10 21 12.5 15 15; p 7 15 6 19.4 9.4 19.4 10 15; p 9 10 9 7 12 7"
    Bullet "o 12 9 4 6.4 180 360 + p 16 21 + p 8 21 + p 8 9; p 8 16.6 16 16.6"
    Infinite "o 7 12 4.4 4.4 45 315 + p 14.1 15.1 + o 17 12 4.4 4.4 135 -135 + p 10.1 15.1"
    Reload "o 12 12 8.6 8.6 -60 200; p 16.6 1.4 16.4 4.8 13 5.4"
    Skull "o 12 10.4 8.4 8 140 400 + p 16 18.4 + p 16 21.4 + p 8 21.4 + p 8 18.4 + p 5.6 15.5; c 8.8 11.4 1.4; c 15.2 11.4 1.4; p 12 14.6 12 16"
    Blast "z 12 2.4 14 8 19 5 16.6 10 22 12 16.6 14 19 19 14 16 12 21.6 10 16 5 19 7.4 14 2 12 7.4 10 5 5 10 8"
    Push "c 5 6 2; p 2.6 19.6 5.6 12.4 12 12.4; p 5.6 12.4 8.6 20; p 13.4 7.4 21 7.4; p 17.6 4 21 7.4 17.6 10.8; p 16 14.6 20 16.6"
    Grenade "c 11 14.6 6.4; p 8.6 8.6 8.6 5 13.4 5 13.4 8.6; p 13.4 5 18 5 20 12"
    Knife "z 3 17 15 5 21 3 19 9 9.4 18; p 3 17 7 21; p 4.8 19 2.4 21.6"
    Bat "z 4.4 17.4 15.6 4.4 19.4 4.4 19.6 8.4 6.6 19.6; p 3 21 5.6 18.4"
    Ball "c 12 12 9.4; o 2.6 12 6.6 9 -62 62; o 21.4 12 6.6 9 118 242"
    Clip "z 7 3 15 3 17 20 9 21; p 8 9 15.8 8.4; p 8.6 15 16.4 14.4"
    // Veículos.
    Moto "c 5 16.4 3.4; c 19 16.4 3.4; p 5 16.4 9 11 15 11 19 16.4 15.4 6.4 12.6 6.4; p 5 10 9 11 12 16.4 15 11"
    Bike "c 5.4 16 3.8; c 18.6 16 3.8; p 5.4 16 9 9 15.6 9 11.4 16 5.4 16; p 9 9 11.4 16; p 7.4 6.6 10.4 6.6; p 18.6 16 14.6 5.6 17.6 5.6"
    Boat "z 2.6 14.4 21.4 14.4 18 20 6 20; p 11 14.4 11 3 18.6 11.4 11 11.4; p 7.6 11.4 11 6"
    Heli "p 3 4 19 4; p 11 4 11 8; o 11 13 6.6 5 -90 90 + p 8 18 + p 5.4 13.6 + p 2 9 + p 8 8 + p 11 8; p 11 8 13 13 17.4 13; p 5.6 21.4 17 21.4"
    Plane "z 12 2.4 13.8 5 13.8 9.4 21.6 14.4 21.6 16.6 13.8 14.4 13.4 18.6 16 20.6 16 22 12 21 8 22 8 20.6 10.6 18.6 10.2 14.4 2.4 16.6 2.4 14.4 10.2 9.4 10.2 5"
    Truck "p 4 17 2 17 2 5.4 14 5.4 14 17 9.2 17; p 14 9 18.4 9 22 13 22 17 20.4 17; c 6.6 17.4 2.3; c 17.8 17.4 2.3"
    Bus "z 3 4.6 21 4.6 21 17 3 17; p 3 11 21 11; p 9 4.6 9 11; p 15 4.6 15 11; c 7.4 17.8 2; c 16.6 17.8 2"
    Jeep "p 4.4 16.6 2 16.6 2 10.6 5 10.6 6.6 5 16 5 17.4 10.6 22 10.6 22 16.6 19.6 16.6; p 10 16.6 14 16.6; p 5 10.6 17.4 10.6; c 7.2 17 2.8; c 16.8 17 2.8"
    Tractor "c 7.4 15.6 5; c 18.6 17.6 3; p 6 10.4 6 4 12.4 4 14 11 20.6 11 20.6 14.8; p 12.4 16.4 15.6 17.4"
    Wrench "o 16.4 7.6 5 5 -20 -250 + p 3.6 17 + o 5.4 18.8 2.4 2.4 220 45 + p 14.4 12.4; p 21 6 17.6 9 15 6.4 18 3"
    Fuel "z 4 3.4 14 3.4 14 20.6 4 20.6; p 4 10 14 10; p 2.6 20.6 15.4 20.6; p 14 12.4 17 12.4 17 17 + o 18.6 17 1.6 1.6 180 0 + p 20.2 8.6 + p 17.4 5.4"
    Flame "z 12.4 2.4 13 7 17 10.4 18.6 14.4 17.6 18.6 14.6 21.4 9.4 21.4 6.4 18.6 5.4 14.4 7.4 10.4 9.4 12 11 7.4; p 12 21 10 18.4 12 14.8 14 18.4 12 21"
    Drop "o 12 14.6 6.8 6.8 -30 210 + p 12 2.6 + p 17.9 11.2"
    Brush "p 20.6 3.4 11 12.4; p 18 2.6 21.4 6; o 8 16 4 4 -45 120 + p 2.6 20.6 + o 8 16 4 4 180 315"
    Wheel "c 12 12 9.4; c 12 12 2.4; p 2.8 10.6 9.6 11.4; p 21.2 10.6 14.4 11.4; p 12 14.4 12 21.2"
    Flip "o 12 12 8.6 8.6 160 330; p 20 3.4 19.6 7.8 15.2 7.4; p 5 17 19 17; p 8 20.6 16 20.6"
    Stop "z 8 2.6 16 2.6 21.4 8 21.4 16 16 21.4 8 21.4 2.6 16 2.6 8; p 7.6 12 16.4 12"
    Feather "p 3.4 20.6 14 10; p 6.4 17.6 6 12 13 4.6 20.6 3.4 19.4 11 12 18 6.4 17.6; p 10.4 13.6 15 13.6"
    Unlock "z 4.6 10.6 19.4 10.6 19.4 21 4.6 21; o 12 7.4 4.6 4.8 180 350 ; p 7.4 7.4 7.4 10.6; p 12 14.6 12 17"
    Lock "z 4.6 10.6 19.4 10.6 19.4 21 4.6 21; p 7.4 10.6 7.4 7.4 + o 12 7.4 4.6 4.8 180 360 + p 16.6 10.6; p 12 14.6 12 17"
    Trash "p 3.6 6.4 20.4 6.4; p 8.6 6.4 9.4 3 14.6 3 15.4 6.4; p 5.6 6.4 6.8 21 17.2 21 18.4 6.4; p 10 10.6 10.2 17; p 14 10.6 13.8 17"
    Camera "z 2.6 7 7 7 8.6 4 15.4 4 17 7 21.4 7 21.4 20 2.6 20; c 12 13.2 4"
    Signal "d 12 12; o 12 12 4.4 4.4 -50 50; o 12 12 4.4 4.4 130 230; o 12 12 9 9 -50 50; o 12 12 9 9 130 230"
    // Lugares.
    Flag "p 5 21.6 5 3 18.6 3 15.4 7.6 18.6 12.2 5 12.2"
    Save "z 4 3.4 16.6 3.4 20.4 7.2 20.4 20.6 4 20.6; p 8 3.4 8 8.4 14.6 8.4 14.6 3.4; p 7.4 20.6 7.4 13.6 17 13.6 17 20.6"
    Back "p 8.6 4 3.6 9 8.6 14; p 3.6 9 14.6 9 + o 14.6 14.4 5.4 5.4 -90 90 + p 9 19.8"
    Map "z 3 5.4 9 3 15 5.4 21 3 21 18.6 15 21 9 18.6 3 21; p 9 3 9 18.6; p 15 5.4 15 21"
    City "p 2 21 22 21; p 4 21 4 9.6 10 9.6 10 21; p 10 13 10 3 17 3 17 21; p 17 12 20.4 12 20.4 21; p 13.4 7 13.5 7; p 13.4 11.4 13.5 11.4; p 13.4 15.8 13.5 15.8; d 7 13.6; d 7 17.4"
    Home "p 2.6 11.6 12 3.4 21.4 11.6; p 5 9.8 5 20.6 19 20.6 19 9.8; p 9.6 20.6 9.6 14 14.4 14 14.4 20.6"
    Bed "p 2.4 5 2.4 19.6; p 2.4 16 21.6 16 21.6 19.6; p 21.6 16 21.6 11.4 10.4 8.6 10.4 16; c 6.4 11.4 2"
    Food "p 6 2.6 6 21.4; p 3 2.6 3 8 + o 6 8 3 3 180 0 + p 9 2.6; p 17 13.4 17 21.4; z 17 2.6 20 7 20 13.4 17 13.4"
    Shop "z 4 7.6 20 7.6 21 21 3 21; o 12 8 4.4 5.4 180 360"
    Factory "z 2.6 21 2.6 10 8.6 14 8.6 10 14.6 14 14.6 3.4 19 3.4 21.4 21; p 6.4 17.6 6.5 17.6; p 11.4 17.6 11.5 17.6; p 16.4 17.6 16.5 17.6"
    Palm "p 11 21.6 12.4 9; p 12.4 9 7 6.6 2.6 9.6; p 12.4 9 17.6 6.4 21.6 10; p 12.4 9 8.6 3.4 4.6 3.6; p 12.4 9 15.6 3.4 19.4 3.8; p 5 21.6 19 21.6"
    Island "o 12 20 9 6.4 180 360; p 2 20 22 20; p 12.4 13.6 13 6; p 13 6 8.6 5 6 7.6; p 13 6 17 4 20 7"
    Ticket "z 2.6 6 21.4 6 21.4 10 19.6 12 21.4 14 21.4 18 2.6 18 2.6 14 4.4 12 2.6 10; p 14.6 9 14.6 10.4; p 14.6 13.6 14.6 15"
    // Mundo.
    Sun "c 12 12 4.4; p 12 2 12 4; p 12 20 12 22; p 2 12 4 12; p 20 12 22 12; p 4.9 4.9 6.3 6.3; p 17.7 17.7 19.1 19.1; p 4.9 19.1 6.3 17.7; p 17.7 6.3 19.1 4.9"
    Dawn "o 12 16 4.8 4.8 180 360; p 2 16 4 16; p 20 16 22 16; p 5 9 6.4 10.4; p 19 9 17.6 10.4; p 12 3 12 8; p 9.4 5.4 12 3 14.6 5.4; p 4 20.4 20 20.4"
    Dusk "o 12 16 4.8 4.8 180 360; p 2 16 4 16; p 20 16 22 16; p 5 9 6.4 10.4; p 19 9 17.6 10.4; p 12 3 12 8; p 9.4 5.6 12 8 14.6 5.6; p 4 20.4 20 20.4"
    Moon "o 11.4 12.6 8.8 8.8 20 270 + o 17.4 6.6 7 7 200 70"
    Cloud "o 7.4 14.6 4.6 4.6 90 250 + o 12 9.6 5.4 5.4 190 340 + o 17.6 14.8 4.4 4.4 -90 90 + p 7.4 19.2"
    Rain "o 7.4 10.6 4.4 4.4 90 250 + o 12 6.6 4.8 4.4 190 340 + o 17.6 10.8 4.2 4.2 -90 90 + p 7.4 15; p 8 18 7 21; p 12.6 18 11.6 21; p 17.2 18 16.2 21"
    Storm "o 7.4 10 4.4 4.4 90 250 + o 12 6.4 4.8 4.4 190 340 + o 17.6 10.2 4.2 4.2 -90 90 + p 7.4 14.4; p 13 12.4 10 17.4 14 17.4 11 22"
    Fog "o 8 9 4 4 160 260 + o 12.6 7.6 5 4.6 200 340 + o 17.4 9.4 3.4 3.4 -80 20; p 3 13 21 13; p 5 17 19 17; p 8 21 16 21"
    Cyclone "o 12 12 3 3 0 360; o 12 12 7 7 180 330; o 12 12 7 7 0 150; p 5 12 5 4; p 19 12 19 20"
    Pause "c 12 12 9.4; p 9.6 8.4 9.6 15.6; p 14.4 8.4 14.4 15.6"
    Slow "c 12 13.4 8.4; p 12 9 12 13.4 9 15.4; p 9.4 2.4 14.6 2.4; p 12 2.4 12 5"
    Weight "p 12 3 12 14.6; p 6.6 9.4 12 14.8 17.4 9.4; p 4 20.6 20 20.6"
    Broom "p 12 2.4 12 10; z 7 10 17 10 19.4 21.4 4.6 21.4; p 9.4 21.4 9.8 16.4; p 14.6 21.4 14.2 16.4"
    Traffic "z 7.6 2.4 16.4 2.4 16.4 21.6 7.6 21.6; c 12 6.8 1.5; c 12 12 1.5; c 12 17.2 1.5"
    // Bagunça.
    Waves "c 12 12 2; o 12 12 6 6 0 360; o 12 12 10 10 0 360"
    Bubble "o 12 12 9.6 9.6 0 360; o 12 12 6 6 190 260; c 12 14.6 1.8"
    Meteor "c 8 16 5; p 10.6 9.6 18.6 2.6; p 14.6 12.4 21.6 6.4; p 14 17 19.4 12.6"
    Hole "o 12 12 10 4.4 0 360; c 12 12 2; o 12 12 6 9 200 340; o 12 12 6 9 20 160"
    Quake "p 2 12 5.4 12 7.4 6 10.4 19 13.4 4.4 16.4 16 18.4 12 22 12"
    Lift "p 5 13 3 13 3 9.6 5 8.6 7 5 14 5 16.4 8.6 19 9.6 19 13 17 13; c 7 13 1.8; c 15 13 1.8; p 11 21.6 11 17; p 8.6 19 11 16.6 13.4 19"
    Fist "z 5 9.4 5 7 8.4 6 11.6 5 15 5.6 18.4 7 19 13 16.4 17 16 21 8.4 21 8 17 5 14; p 8.4 6 8.4 11; p 11.8 5 11.8 11; p 15 5.6 15 11; p 5 13 12 13"
    Magnet "p 5 4 5 12 + o 12 12 7 7 180 0 + p 19 4; p 9.6 4 9.6 12 + o 12 12 2.4 2.4 180 0 + p 14.4 4; p 5 4 9.6 4; p 14.4 4 19 4; p 5 8 9.6 8; p 14.4 8 19 8"
    Trophy "p 7 3 17 3 17 9 + o 12 9 5 5 0 180 + p 7 3; p 12 14 12 20.6; p 8 20.6 16 20.6; p 7 5 3.4 5 3.4 7.4 7 10.4; p 17 5 20.6 5 20.6 7.4 17 10.4"
    // Aparência.
    Speech "z 3 4 21 4 21 16.4 12 16.4 7.4 20.8 7.4 16.4 3 16.4; p 8 13 12 7 16 13; p 9.4 11 14.6 11"
    Palette "o 12 12 9.4 9.4 90 395 + o 17 15.4 2.4 2.4 -10 90 + p 14.6 17.8 + p 13.6 20 + p 12 21.4; d 7.4 11; d 10.6 7; d 15.6 8"
    Side "z 2.6 4 21.4 4 21.4 20 2.6 20; p 9.4 4 9.4 20; p 5 8 7 8; p 5 11.4 7 11.4"
    Resize "p 14 3.4 20.6 3.4 20.6 10; p 20.6 3.4 13.6 10.4; p 10 20.6 3.4 20.6 3.4 14; p 3.4 20.6 10.4 13.6"
    Glass "z 3 8 16 8 16 21 3 21; p 8 5.4 8 3 21 3 21 16 18.6 16; p 6.4 17.6 12.6 11.4"
    Play "c 12 12 9.4; z 10 8 16 12 10 16"
    Memory "z 6 6 18 6 18 18 6 18; p 9.4 2.4 9.4 6; p 14.6 2.4 14.6 6; p 9.4 18 9.4 21.6; p 14.6 18 14.6 21.6; p 2.4 9.4 6 9.4; p 2.4 14.6 6 14.6; p 18 9.4 21.6 9.4; p 18 14.6 21.6 14.6"
    Ruler "z 2.6 15.4 15.4 2.6 21.4 8.6 8.6 21.4; p 7 11 9 13; p 10.4 7.6 13.4 10.6; p 13.8 4.2 15.8 6.2"
    Spark "z 12 2.6 14 10 21.4 12 14 14 12 21.4 10 14 2.6 12 10 10"
    Swap "p 3 8 20.4 8; p 16.4 4 20.4 8 16.4 12; p 21 16 3.6 16; p 7.6 12 3.6 16 7.6 20"
    Search "c 10.4 10.4 7; p 15.6 15.6 21.4 21.4"
    Folder "z 2.6 5 9 5 11.4 7.6 21.4 7.6 21.4 19.6 2.6 19.6"
    Music "c 6.6 18 2.8; c 17.4 16 2.8; p 9.4 18 9.4 5.4 20.2 3 20.2 16"
    Animal "c 12 15.6 4.2; c 5.4 11 1.7; c 9.4 6.4 1.7; c 14.6 6.4 1.7; c 18.6 11 1.7"
    Shirt "z 8 3.4 16 3.4 22 7.4 19.4 11.6 17.4 10.6 17.4 20.8 6.6 20.8 6.6 10.6 4.6 11.6 2 7.4; o 12 3.4 3.4 3 0 180"
    Eye "o 12 12 10 6.6 180 360; o 12 12 10 6.6 0 180; c 12 12 3"
    Teleport "o 12 19 8 2.6 0 360; p 12 15.6 12 3; p 7.4 7.4 12 2.8 16.6 7.4"
    // Destaques e páginas da pessoa.
    Sparkles "z 10 4.4 12 11 18.4 13 12 15 10 21.4 8 15 1.8 13 8 11; p 18.6 2.2 18.6 7.4; p 16 4.8 21.2 4.8; d 20 19"
    Clapper "z 3 10.4 21 10.4 21 20.8 3 20.8; z 2.9 8.4 2.2 5.4 19.4 2.2 20.1 5.2; p 7.4 4.5 9.2 7.2; p 12.9 3.5 14.7 6.2"
    Picture "z 2.6 4.4 21.4 4.4 21.4 19.6 2.6 19.6; c 8 9.4 1.8; p 3 17.4 8.6 13 12 16 16.2 10.8 21 16"
    Calendar "z 3 5 21 5 21 21 3 21; p 3 10 21 10; p 8 2.4 8 6.8; p 16 2.4 16 6.8; p 8.4 15.4 11 18 15.8 13"
    Medal "c 12 14.8 6.4; p 8.8 9.2 5.4 2.6; p 15.2 9.2 18.6 2.6; p 9.4 15 11.3 16.9 14.7 13"
    Ramp "z 2.4 20.6 18 20.6 18 12.4; p 5 11 16.6 4.4; p 11.6 3.4 17 4.2 14.6 9"
    Rewind "z 11.4 6 3 12 11.4 18; z 20.8 6 12.4 12 20.8 18"
    Record "c 12 12 9.4; c 12 12 3.4; c 12 12 1.6"
    History "o 12.4 12 8.8 8.8 -150 150; p 4.2 2.8 4.6 7.8 9.4 7.4; p 12.4 7.2 12.4 12 15.8 14.2"
    Switch "o 7.8 12 5.6 5.6 90 270 + o 16.2 12 5.6 5.6 -90 90 + p 7.8 17.6; c 16.2 12 2.4"
    Layers "z 12 2.8 21.2 7.8 12 12.8 2.8 7.8; p 3.2 12.2 12 17 20.8 12.2; p 3.2 16.4 12 21.2 20.8 16.4"
    Keyboard "z 2.4 5.6 21.6 5.6 21.6 18.4 2.4 18.4; d 6.4 9.8; d 10.2 9.8; d 13.8 9.8; d 17.6 9.8; p 7.6 14.4 16.4 14.4"
    Gift "z 3 8 21 8 21 12 3 12; p 5 12 5 21 19 21 19 12; p 12 8 12 21; o 8.6 5.6 3.4 2.4 0 360; o 15.4 5.6 3.4 2.4 0 360"
}

/// Rótulo exato, em português.
const NAMES: &[(&str, Icon)] = &[
    ("Destaques", Icon::Sparkles), ("Recentes", Icon::History), ("Ligado agora", Icon::Switch), ("Perfis", Icon::Layers),
    ("Atalhos", Icon::Keyboard), ("Desafios e recordes", Icon::Trophy),
    ("Dinheiro", Icon::Cash), ("Jogador", Icon::Person), ("Personagem", Icon::Dumbbell), ("Polícia", Icon::Star),
    ("Armas", Icon::Aim), ("Veículos", Icon::Car), ("Guarda-costas", Icon::Guard), ("Teleporte", Icon::Pin),
    ("Mundo", Icon::Globe), ("Bagunça", Icon::Bolt), ("Aparência", Icon::Sliders), ("Desligar tudo", Icon::Power),
    // Dinheiro.
    ("Encher a carteira", Icon::Wallet), ("Carteira sempre cheia", Icon::Infinite), ("Esvaziar a carteira", Icon::Minus),
    ("Pôr 1 mil na carteira", Icon::Plus), ("Pôr 5 mil na carteira", Icon::Plus), ("Depositar no banco", Icon::Bank),
    ("Depositar o máximo", Icon::Bank),
    // Jogador.
    ("Imortal", Icon::Shield), ("Curar", Icon::Heart), ("Colete", Icon::Vest), ("Regenerar vida", Icon::Pulse),
    ("Voar", Icon::Wings), ("Velocidade do voo", Icon::Gauge), ("Correr mais", Icon::Run), ("Fôlego infinito", Icon::Wind),
    ("Foco infinito", Icon::Focus), ("Não cair", Icon::Fall), ("Super pulo", Icon::Jump), ("Invisível", Icon::Hidden),
    ("Ninguém te nota", Icon::Mute),
    // Polícia.
    ("Nunca procurado", Icon::Ban), ("Limpar estrelas", Icon::Broom), ("Quantas estrelas", Icon::Star),
    ("Chamar a polícia", Icon::Siren), ("Polícia te ignora", Icon::Mute), ("Sem viaturas na rua", Icon::Badge),
    // Armas.
    ("Personalizar a arma", Icon::Wrench), ("Pacotes de armas", Icon::Gift), ("Meus conjuntos", Icon::Save),
    ("Sem recuo", Icon::Weight), ("Sem espalhar", Icon::Focus), ("Mira assistida", Icon::Aim), ("Tiros especiais", Icon::Spark),
    ("Poderes", Icon::Fist), ("Tiro incendiário", Icon::Flame), ("Arma de gravidade", Icon::Feather),
    ("Arma que atira carros", Icon::Car), ("Tiro que teleporta", Icon::Teleport), ("Superforça", Icon::Fist),
    ("Telecinese", Icon::Eye), ("Pegar ou jogar", Icon::Lift), ("Largar", Icon::Fall), ("Pouso explosivo", Icon::Blast),
    ("Pegar o essencial", Icon::Rifle), ("Pacote furtivo", Icon::Hidden), ("Pacote pesado", Icon::Rocket),
    ("Pacote policial", Icon::Badge), ("Pacote atirador", Icon::Sniper), ("Pacote de rua", Icon::Bat),
    ("Pegar o conjunto 1", Icon::Gun), ("Pegar o conjunto 2", Icon::Gun), ("Pegar o conjunto 3", Icon::Gun),
    ("Guardar no conjunto 1", Icon::Save), ("Guardar no conjunto 2", Icon::Save), ("Guardar no conjunto 3", Icon::Save),
    ("Montar a melhor versão", Icon::Star), ("Silenciador", Icon::Mute), ("Cores e camuflagem", Icon::Palette),
    ("Mira", Icon::Aim), ("Boca do cano", Icon::Blast), ("Pente", Icon::Bullet), ("Cano", Icon::Ruler),
    ("Lanterna e laser", Icon::Bolt), ("Coronha", Icon::Side), ("Mira de ferro", Icon::Aim), ("Camuflagem", Icon::Palette),
    ("Pegar arma", Icon::Gun), ("Encher munição", Icon::Bullet), ("Munição infinita", Icon::Infinite),
    ("Sem recarregar", Icon::Reload), ("Matar com um tiro", Icon::Skull), ("Tiro explosivo", Icon::Blast),
    ("Tiro que arremessa", Icon::Push), ("Pistolas", Icon::Gun), ("Revólveres", Icon::Gun),
    ("Submetralhadoras", Icon::Rifle), ("Fuzis de assalto", Icon::Rifle), ("Rifles", Icon::Rifle), ("Escopetas", Icon::Rifle),
    ("Rifles de precisão", Icon::Sniper), ("Metralhadoras", Icon::Rifle), ("Lançadores", Icon::Rocket),
    ("Armas especiais", Icon::Spark), ("Arremesso", Icon::Grenade), ("Facas e lâminas", Icon::Knife),
    ("Tacos e ferramentas", Icon::Bat), ("Esporte e brinquedos", Icon::Ball), ("Acessórios", Icon::Clip),
    // Veículos.
    ("Garagem", Icon::Home), ("Oficina", Icon::Wrench), ("Versões de fábrica", Icon::Siren), ("Truques", Icon::Spark),
    ("Aderência", Icon::Weight),
    ("Criar veículo", Icon::Plus), ("Piloto automático", Icon::Wheel), ("Pintura", Icon::Brush), ("Consertar", Icon::Wrench),
    ("Indestrutível", Icon::Shield), ("Tirar rastreador", Icon::Signal), ("Conserto automático", Icon::Reload),
    ("Nitro infinito", Icon::Flame), ("Gasolina infinita", Icon::Fuel), ("Potência", Icon::Gauge), ("Turbo", Icon::Bolt),
    ("Pulo do carro", Icon::Jump), ("Desvirar", Icon::Flip), ("Parar na hora", Icon::Stop), ("Sem gravidade", Icon::Feather),
    ("Destrancar o mais perto", Icon::Unlock), ("Explodir o último", Icon::Blast), ("Apagar o último", Icon::Trash),
    ("Fotografar os que faltam", Icon::Camera), ("Pintar as duas cores", Icon::Drop),
    ("Super esportivos", Icon::Car), ("Esportivos", Icon::Car), ("Clássicos", Icon::Car), ("Muscle", Icon::Car),
    ("Cupês e sedãs", Icon::Car), ("SUVs e picapes", Icon::Jeep), ("Off-road", Icon::Jeep), ("Vans e ônibus", Icon::Bus),
    ("Motos", Icon::Moto), ("Bicicletas", Icon::Bike), ("Barcos", Icon::Boat), ("Helicópteros", Icon::Heli),
    ("Aviões", Icon::Plane), ("Polícia e militar", Icon::Siren), ("Trabalho e indústria", Icon::Tractor),
    ("Reboques e trens", Icon::Truck), ("Ir até o marcador", Icon::Flag), ("Passear sem destino", Icon::Map),
    ("Jeito de dirigir", Icon::Traffic), ("Assumir o volante", Icon::Wheel),
    // Guarda-costas.
    ("Chamar guarda-costas", Icon::Plus), ("Quem chamar", Icon::People), ("Armas deles", Icon::Gun),
    ("Dispensar todos", Icon::Minus),
    // Teleporte.
    ("Ir ao marcador", Icon::Flag), ("Salvar este lugar", Icon::Save), ("Lugares salvos", Icon::Save), ("Ir ao último lugar salvo", Icon::Teleport),
    ("Voltar para onde eu estava", Icon::Back), ("Apagar um lugar", Icon::Trash),
    ("Interior e natureza", Icon::Palm), ("Ilhas", Icon::Island), ("Cidades menores", Icon::Home),
    ("Empresas e outros", Icon::City), ("Polícia, hospital e governo", Icon::Siren), ("Diversão e lazer", Icon::Ticket),
    ("Comida e bebida", Icon::Food), ("Postos de gasolina", Icon::Fuel), ("Casas e apartamentos", Icon::Home),
    ("Hotéis e motéis", Icon::Bed), ("Indústria", Icon::Factory), ("Natureza e pontos famosos", Icon::Palm),
    ("Serviços", Icon::Wrench), ("Lojas", Icon::Shop), ("Transporte", Icon::Bus),
    // Mundo.
    ("Hora do dia", Icon::Clock), ("Parar o relógio", Icon::Pause), ("Clima", Icon::Cloud), ("Carros e pessoas", Icon::Traffic),
    ("Velocidade do jogo", Icon::Slow), ("Gravidade", Icon::Weight), ("Vento", Icon::Wind), ("Relâmpago", Icon::Storm),
    ("Todo mundo foge", Icon::Run), ("Limpar a área", Icon::Broom), ("Revelar o mapa inteiro", Icon::Map),
    ("Salvar o jogo", Icon::Save), ("Madrugada, 03:00", Icon::Moon), ("Amanhecer, 06:00", Icon::Dawn),
    ("Manhã, 09:00", Icon::Sun), ("Meio-dia, 12:00", Icon::Sun), ("Tarde, 16:00", Icon::Sun), ("Pôr do sol, 19:00", Icon::Dusk),
    ("Noite, 22:00", Icon::Moon), ("Meia-noite, 00:00", Icon::Moon), ("Deixar com o jogo", Icon::Reload),
    ("Sol", Icon::Sun), ("Céu limpo", Icon::Sun), ("Poucas nuvens", Icon::Cloud), ("Nublado", Icon::Cloud),
    ("Fechado", Icon::Cloud), ("Bruma", Icon::Fog), ("Névoa leve", Icon::Fog), ("Neblina", Icon::Fog), ("Garoa", Icon::Rain),
    ("Pancada de chuva", Icon::Rain), ("Chuva", Icon::Rain), ("Chuva forte", Icon::Rain), ("Tempestade de raios", Icon::Storm),
    ("Tempestade tropical", Icon::Storm), ("Furacão", Icon::Cyclone), ("Tempestade de areia", Icon::Wind),
    // Bagunça.
    ("Onda de choque", Icon::Waves), ("Campo de força", Icon::Bubble), ("Chuva de meteoros", Icon::Meteor),
    ("Buraco negro", Icon::Hole), ("Terremoto", Icon::Quake), ("Carros voadores", Icon::Lift), ("Briga geral", Icon::Fist),
    ("Pôr fogo em todos", Icon::Flame), ("Explodir os carros", Icon::Blast),
    ("Mais bagunça", Icon::Bolt), ("Tornado", Icon::Cyclone), ("Chuva de carros", Icon::Rain), ("Gente voando", Icon::People),
    ("Ímã de carros", Icon::Magnet), ("Explosão em cadeia", Icon::Blast), ("Carros na lua", Icon::Moon),
    ("Rastro de fogo", Icon::Flame), ("Toque de fogo", Icon::Spark), ("Tamanho da bagunça", Icon::Resize),
    ("Banco ejetor", Icon::Rocket),
    // Desafios.
    ("Diretor de cinema", Icon::Clapper), ("Quando filmar", Icon::Camera), ("Ritmo dos cortes", Icon::Bolt), ("Filmar agora", Icon::Play),
    ("Devolver a câmera", Icon::Back), ("Barras de cinema", Icon::Page), ("Tela do jogo", Icon::Eye), ("Fuga com nota", Icon::Medal), ("Melhor fuga", Icon::Trophy),
    ("Todos contra você", Icon::Fist), ("Sobreviver com 6 estrelas", Icon::Star),
    ("Medir ao volante", Icon::Gauge), ("Recordes", Icon::Trophy), ("0 a 100 km/h", Icon::Clock), ("0 a 200 km/h", Icon::Clock),
    ("Velocidade máxima", Icon::Gauge), ("Salto mais longo", Icon::Ruler), ("Mais tempo no ar", Icon::Wings),
    ("Melhor derrapagem", Icon::Wheel), ("Tempo com 6 estrelas", Icon::Star), ("Rodadas vencidas", Icon::Fist),
    ("Apagar recordes", Icon::Trash),
    // Dirigir.
    ("Dirigir", Icon::Wheel), ("Drift", Icon::Flip), ("Freio", Icon::Stop), ("Ao buzinar", Icon::Bell),
    ("Altura do pulo do carro", Icon::Jump), ("Velocidade de cruzeiro", Icon::Gauge), ("Andar sobre a água", Icon::Boat),
    ("Planar", Icon::Wings),
    // Aparência.
    ("Idioma / Language", Icon::Speech), ("Cores", Icon::Palette), ("Lado da tela", Icon::Side), ("Tamanho", Icon::Resize),
    ("Transparência", Icon::Glass), ("Animações", Icon::Play), ("Velocímetro", Icon::Gauge), ("Unidade", Icon::Ruler),
    ("Posição e hora", Icon::Clock), ("Lembrar opções", Icon::Memory),
    // Personagem.
    ("Virar outra pessoa ou bicho", Icon::Animal), ("Voltar a ser você", Icon::Person), ("Trocar Jason e Lucia", Icon::Swap), ("Pessoa aleatória", Icon::Spark),
    ("De novo, com outra roupa", Icon::Shirt), ("Refazer seu personagem", Icon::Wrench), ("Famosos da história", Icon::Star), ("Polícia e militares", Icon::Siren),
    ("Trabalhadores", Icon::Factory), ("Estilosos", Icon::Shirt), ("Esporte e praia", Icon::Ball), ("Perigosos e esquisitos", Icon::Skull),
    ("Cachorros e gatos", Icon::Animal), ("Bichos selvagens", Icon::Palm), ("Fazenda, aves e pequenos", Icon::Feather), ("Bichos do mar", Icon::Waves),
    // Animações.
    ("Dançar e outras animações", Icon::Music), ("Parar animação", Icon::Stop), ("Repetir a última", Icon::Reload), ("Dançar", Icon::Music),
    ("Fotos e poses", Icon::Camera), ("Sentar e deitar", Icon::Bed), ("Trabalhar", Icon::Wrench), ("Exercícios", Icon::Dumbbell),
    ("Dia a dia", Icon::Food), ("Engraçadas", Icon::Spark), ("Hip hop", Icon::Music), ("Hip hop animado", Icon::Music),
    ("Latina leve", Icon::Music), ("Latina", Icon::Music), ("Rock", Icon::Bolt), ("Rock animado", Icon::Bolt),
    ("Rock no máximo", Icon::Bolt), ("Eletrônica", Icon::Pulse), ("Eletrônica animada", Icon::Pulse), ("Eletrônica no máximo", Icon::Pulse),
    ("Mãos para cima", Icon::Lift), ("Mãos para cima no máximo", Icon::Lift), ("Dança sem jeito", Icon::Fall), ("Hip hop sem jeito", Icon::Fall),
    ("Selfie", Icon::Camera), ("Selfie no espelho", Icon::Camera), ("Filmar com o celular", Icon::Camera), ("Filmar por cima", Icon::Camera),
    ("Tirar foto", Icon::Camera), ("Braços cruzados", Icon::Person), ("De guarda", Icon::Guard), ("Encostar na parede", Icon::Side),
    ("Comemorar", Icon::Star), ("Pose de rua", Icon::City), ("Olhar de binóculo", Icon::Eye), ("Olhar o mapa", Icon::Map),
    ("Sentar no chão", Icon::Person), ("Meditar", Icon::Focus), ("Ler no chão", Icon::Page), ("Sentar no meio-fio", Icon::Person),
    ("Sentar no degrau", Icon::Person), ("Sentar encostado", Icon::Side), ("Sentado no celular", Icon::Signal), ("Deitar de costas", Icon::Bed),
    ("Deitar de lado", Icon::Bed), ("Tomar sol", Icon::Sun), ("Dormir no chão", Icon::Moon), ("Deitado no celular", Icon::Signal),
    ("Deitado no notebook", Icon::Page), ("Varrer", Icon::Broom), ("Passar pano", Icon::Drop), ("Soprar folhas", Icon::Wind),
    ("Passar o rastelo", Icon::Broom), ("Martelar", Icon::Wrench), ("Usar a furadeira", Icon::Wrench), ("Soldar", Icon::Flame),
    ("Limpar janela", Icon::Glass), ("Lavar com mangueira", Icon::Drop), ("Cortar legumes", Icon::Knife), ("Segurar placa de obra", Icon::Warn),
    ("Anotar na prancheta", Icon::Page), ("Inspecionar", Icon::Search), ("Abdominal", Icon::Dumbbell), ("Ioga", Icon::Focus),
    ("Burpee", Icon::Jump), ("Rosca direta", Icon::Dumbbell), ("Elevação lateral", Icon::Dumbbell), ("Alongar os braços", Icon::Run),
    ("Alongar", Icon::Run), ("Beber", Icon::Glass), ("Fumar", Icon::Flame), ("Comer sanduíche", Icon::Food),
    ("Mexer no celular", Icon::Signal), ("Ler revista", Icon::Page), ("Esperar", Icon::Clock), ("Pescar", Icon::Waves),
    ("Bater bola de basquete", Icon::Ball), ("Beber até tontear", Icon::Cyclone), ("Desmaiar", Icon::Fall), ("Chorar no meio-fio", Icon::Drop),
    ("Surtar de estresse", Icon::Blast), ("Passar mal", Icon::Warn), ("Sem fôlego", Icon::Wind), ("Espiar pela janela", Icon::Eye),
    ("Não cair do veículo", Icon::Moto), ("Respirar embaixo d'água", Icon::Bubble), ("Limpar sangue e sujeira", Icon::Drop),
    // Câmera.
    ("Câmera", Icon::Camera), ("Câmera livre", Icon::Camera), ("Tempo na câmera", Icon::Slow), ("Girar em volta", Icon::Cyclone),
    ("Velocidade do giro", Icon::Gauge), ("Marcar ponto", Icon::Pin), ("Passar pelos pontos", Icon::Play),
    ("Duração do trajeto", Icon::Clock), ("Tirar o último ponto", Icon::Back), ("Apagar os pontos", Icon::Trash),
    ("Olhar sempre para você", Icon::Eye), ("Velocidade da câmera", Icon::Gauge), ("Suavidade", Icon::Feather),
    ("Câmera na mão", Icon::Quake), ("Esconder a tela", Icon::Hidden),
    // Pessoas, animais e objetos.
    ("Pessoas e animais", Icon::People), ("Criar uma pessoa", Icon::Person), ("Criar um grupo", Icon::People),
    ("Quem criar", Icon::Shirt), ("O que vão fazer", Icon::Run), ("Pessoas armadas", Icon::Gun), ("Animais", Icon::Animal),
    ("Apagar todos", Icon::Trash), ("Objetos e rampas", Icon::Lift),
    ("Rampa para carro", Icon::Ramp), ("Looping (experimental)", Icon::Infinite), ("Obras e barreiras", Icon::Traffic),
    ("Fogo e acampamento", Icon::Flame), ("Festa e palco", Icon::Music), ("Praia e lazer", Icon::Palm),
    ("Casa e rua", Icon::Home), ("Coisas estranhas", Icon::Spark), ("Soltar com peso", Icon::Weight),
    ("Soltar aqui", Icon::Fall), ("Desfazer o último", Icon::Back), ("Apagar os objetos", Icon::Trash),
    // Relógio, clima e mar.
    ("Velocidade do relógio", Icon::Gauge), ("Adiantar uma hora", Icon::Right), ("Atrasar uma hora", Icon::Left),
    ("Travar o clima", Icon::Pause), ("Apagar luzes distantes", Icon::City), ("Mar", Icon::Waves),
    // Corrida, dublê e reprise.
    ("Corrida contra você", Icon::Flag), ("Recomeçar", Icon::Reload), ("Parar a corrida", Icon::Stop),
    ("Marcar a largada", Icon::Pin), ("Marcar a chegada", Icon::Flag), ("Apagar uma pista", Icon::Trash),
    ("Dublê: tentar de novo", Icon::Ramp), ("Tentar de novo", Icon::Reload), ("Marcar o ponto", Icon::Pin),
    ("Apagar o ponto", Icon::Trash), ("Gravar batidas", Icon::Record), ("Rever a batida", Icon::Rewind),
    // Cenas.
    ("Cenas prontas", Icon::Picture), ("Pôr do sol na praia", Icon::Dusk), ("Fuga na tempestade", Icon::Storm),
    ("Corrida na chuva", Icon::Flag), ("Pista de saltos", Icon::Ramp), ("Apocalipse de animais", Icon::Animal),
    ("Noite dos zumbis", Icon::Skull), ("Baile na praia", Icon::Music), ("Encontro de carros", Icon::Car),
    ("No olho do furacão", Icon::Cyclone), ("Manhã no pântano", Icon::Palm), ("Minhas cenas", Icon::Save),
    ("Desfazer a cena", Icon::Back), ("Guardar este momento", Icon::Save), ("Perseguição viva", Icon::Siren),
    ("Desafio do dia", Icon::Calendar), ("Vibração do menu", Icon::Signal), ("Passeio", Icon::Palm), ("Caos", Icon::Bolt),
    ("Novo atalho", Icon::Plus), ("Abrir pelo controle", Icon::Pad), ("Abrir pelo teclado", Icon::Keyboard),
    ("Profissional", Icon::Star), ("Durão", Icon::Fist), ("Violento", Icon::Knife), ("Psicopata", Icon::Skull), ("Sem volta", Icon::Flame),
    ("Tunar no máximo", Icon::Star), ("Blindagem", Icon::Shield), ("Blindar tudo", Icon::Shield), ("Lataria blindada", Icon::Shield),
    ("Desempenho", Icon::Gauge), ("Adesivos", Icon::Brush), ("Vidros e interior", Icon::Glass), ("Próxima variação", Icon::Swap),
    ("Abrir tudo", Icon::Unlock), ("Fechar tudo", Icon::Lock), ("Trancar", Icon::Lock), ("Destrancar", Icon::Unlock), ("Capô", Icon::Car),
    ("Já entrar", Icon::Enter), ("Já no máximo", Icon::Star), ("Melhor tempo de hoje", Icon::Clock), ("Ir até um lugar", Icon::Pin),
];

/// Começo de palavra no rótulo, em minúsculas; vale o primeiro que aparecer nesta ordem.
const WORDS: &[(&str, Icon)] = &[
    ("favorit", Icon::Heart), ("busca", Icon::Search), ("procurar", Icon::Search), ("desligar", Icon::Power), ("apagar", Icon::Trash),
    ("remover", Icon::Trash), ("tirar", Icon::Minus), ("limpar", Icon::Broom), ("lavar", Icon::Drop), ("foto", Icon::Camera), ("câmera", Icon::Camera),
    ("salva", Icon::Save), ("guardar", Icon::Save), ("voltar", Icon::Back), ("desfazer", Icon::Back), ("infinit", Icon::Infinite),
    ("roupa", Icon::Shirt), ("traje", Icon::Shirt), ("visual", Icon::Shirt), ("chapéu", Icon::Shirt), ("animal", Icon::Animal),
    ("bicho", Icon::Animal), ("cachorro", Icon::Animal), ("jacaré", Icon::Animal), ("música", Icon::Music), ("rádio", Icon::Music),
    ("dança", Icon::Music), ("pistola", Icon::Gun), ("rifle", Icon::Rifle), ("granada", Icon::Grenade), ("faca", Icon::Knife),
    ("muniç", Icon::Bullet), ("bala", Icon::Bullet), ("mira", Icon::Aim), ("tiro", Icon::Aim), ("arma", Icon::Gun), ("explo", Icon::Blast),
    ("fogo", Icon::Flame), ("raio", Icon::Storm), ("meteor", Icon::Meteor), ("polícia", Icon::Siren), ("policia", Icon::Siren),
    ("estrela", Icon::Star), ("procurad", Icon::Star), ("pneu", Icon::Wheel), ("roda", Icon::Wheel), ("volante", Icon::Wheel),
    ("farol", Icon::Sun), ("luz", Icon::Sun), ("luzes", Icon::Sun), ("neon", Icon::Sun), ("buzina", Icon::Bell), ("porta", Icon::Unlock), ("tranc", Icon::Unlock),
    ("placa", Icon::Id), ("motor", Icon::Gauge), ("veloc", Icon::Gauge), ("turbo", Icon::Bolt), ("nitro", Icon::Flame),
    ("gasolina", Icon::Fuel), ("combust", Icon::Fuel), ("consert", Icon::Wrench), ("tuning", Icon::Wrench), ("peça", Icon::Wrench),
    ("pintura", Icon::Brush), ("tinta", Icon::Brush), ("cor", Icon::Palette), ("cores", Icon::Palette), ("moto", Icon::Moto),
    ("barco", Icon::Boat), ("helic", Icon::Heli), ("avião", Icon::Plane), ("paraquedas", Icon::Feather), ("carro", Icon::Car),
    ("veículo", Icon::Car), ("trânsito", Icon::Traffic), ("gravidade", Icon::Weight), ("pulo", Icon::Jump), ("pular", Icon::Jump),
    ("correr", Icon::Run), ("nadar", Icon::Waves), ("mar", Icon::Waves), ("onda", Icon::Waves), ("vida", Icon::Heart), ("curar", Icon::Heart),
    ("colete", Icon::Vest), ("vento", Icon::Wind), ("chuva", Icon::Rain), ("clima", Icon::Cloud), ("nuve", Icon::Cloud),
    ("noite", Icon::Moon), ("dia", Icon::Sun), ("hora", Icon::Clock), ("relógio", Icon::Clock), ("tempo", Icon::Clock),
    ("marcador", Icon::Flag), ("mapa", Icon::Map), ("lugar", Icon::Pin), ("casa", Icon::Home), ("loja", Icon::Shop), ("pessoa", Icon::People),
    ("gente", Icon::People), ("todos", Icon::People), ("todo", Icon::People), ("amigo", Icon::People), ("grupo", Icon::People), ("dinheiro", Icon::Cash),
    ("mil", Icon::Coins), ("milhão", Icon::Coins), ("milhões", Icon::Coins), ("carteira", Icon::Wallet), ("banco", Icon::Bank),
    ("treino", Icon::Dumbbell), ("relação", Icon::Heart), ("perfil", Icon::Id), ("ver", Icon::Eye), ("mostrar", Icon::Eye),
    ("altura", Icon::Ruler), ("distância", Icon::Ruler), ("tamanho", Icon::Resize), ("força", Icon::Fist), ("aleatóri", Icon::Spark),
    ("surpresa", Icon::Gift), ("parar", Icon::Stop), ("congelar", Icon::Pause), ("criar", Icon::Plus), ("chamar", Icon::Plus), ("ir", Icon::Teleport),
    ("gta", Icon::Spark), ("vice", Icon::City), ("city", Icon::City), ("beach", Icon::Palm), ("port", Icon::Boat),
];

/// As categorias do menu principal, na ordem dele: a coluna da esquerda.
pub static RAIL: LazyLock<Vec<Icon>> = LazyLock::new(|| Page::Root.items().iter().map(|i| of(i).unwrap_or(Icon::Dot)).collect());

/// O ícone de uma linha. Nomes próprios (lugares, carros, armas) ficam sem: repetir o mesmo desenho só cansa.
pub fn of(item: &Item) -> Option<Icon> {
    if matches!(item.kind, Kind::Run(Command::GiveWeapon(..) | Command::Spawn(_) | Command::Place(..) | Command::Paint(_) | Command::Become(_)
        | Command::Animal(_) | Command::Object(_) | Command::SpawnVersion(_) | Command::DriveSpot(..) | Command::MyScene(_) | Command::ForgetScene(_))) {
        return None;
    }
    if matches!(item.kind, Kind::Run(Command::Race(_) | Command::ForgetTrack(_))) {
        return Some(Icon::Flag);
    }
    if matches!(item.kind, Kind::Own(Own::Text)) {
        return Some(Icon::Info);
    }
    // Nome de peça ou de cor da arma; só o atalho do silenciador tem desenho.
    if matches!(item.kind, Kind::Run(Command::GunPart(..))) && item.label != "Silenciador" {
        return None;
    }
    // A mesma dúzia de rótulos volta a cada quadro: a busca acontece uma vez para cada um.
    static KNOWN: LazyLock<Mutex<HashMap<&'static str, Icon>>> = LazyLock::new(|| Mutex::new(NAMES.iter().copied().collect()));
    let mut known = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    Some(*known.entry(item.label).or_insert_with(|| guess(item.label).unwrap_or(match item.kind {
        Kind::Link(Page::Region(_) | Page::Places(..)) => Icon::Pin,
        Kind::Link(_) => Icon::Folder,
        Kind::Choice(_) => Icon::Sliders,
        _ => Icon::Dot,
    })))
}

/// O ícone de um rótulo que não é uma linha do menu.
pub fn named(label: &str) -> Icon {
    NAMES.iter().find(|n| n.0 == label).map_or(Icon::Dot, |n| n.1)
}

fn guess(label: &str) -> Option<Icon> {
    let text = label.to_lowercase();
    let words: Vec<&str> = text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    // Até três letras, a palavra tem que ser igual: "ir" não é "irmão".
    let fits = |w: &str, start: &str| if start.chars().count() <= 3 { w == start } else { w.starts_with(start) };
    WORDS.iter().find(|(start, _)| words.iter().any(|w| fits(w, start))).map(|w| w.1)
}

/// O que um aviso conta: escolhe o ícone e a cor dele. O texto ainda está em português.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mood {
    News,
    Done,
    Trouble,
}

pub fn of_message(text: &str) -> (Icon, Mood) {
    const TROUBLE: &[&str] = &[
        "Não ", "O jogo recusou", "O jogo não", "O jogo demorou", "Nenhum", "Só funciona", "Espere", "Entre ", "Marque", "Você não", "Este ", "Sem ",
        "Destino inv", "Nível inv", "Valor inv", "O teleporte", "O veículo sumiu", "O banco está", "Banco ind", "Carteira ind",
        "Treino ind", "O depósito", "A carteira está", "A carteira já", "Dinheiro só", "Você já tem", "Saia ", "Ainda ",
        "Aperte", "Desligue", "Esta versão", "Fique", "O piloto", "Você ainda", "Vista",
        "Volte a ser", "Termine ", "Só dá", "Só gente", "Pare ", "Sente ", "Volte ao carro", "O ponto ficou", "A batida ficou", "Escolha uma", "O corpo não", "O jogo está salvando", "Use Voltar",
    ];
    if TROUBLE.iter().any(|t| text.starts_with(t)) || text.contains("indisponível") || text.contains("falhou") {
        return (Icon::Warn, Mood::Trouble);
    }
    const STARTS: &[(&str, Icon)] = &[
        ("Carteira", Icon::Wallet), ("Depositad", Icon::Bank), ("Clima", Icon::Cloud), ("Pintad", Icon::Brush), ("Chegou", Icon::Pin),
        ("Indo", Icon::Pin), ("Criando", Icon::Car), ("Pegando", Icon::Gun), ("Guarda-costas", Icon::Guard), ("Foto", Icon::Camera),
        ("Estúdio", Icon::Camera), ("Relação", Icon::Heart), ("Treinando", Icon::Dumbbell), ("Maresia", Icon::Spark), ("Recorde", Icon::Trophy),
        ("Agora você é", Icon::Person), ("Você voltou a ser", Icon::Person), ("Trocando para", Icon::Swap), ("Cores de Natal", Icon::Palette),
    ];
    if let Some(&(_, icon)) = STARTS.iter().find(|s| text.starts_with(s.0)) {
        return (icon, if text.ends_with("...") { Mood::News } else { Mood::Done });
    }
    let by_end = [(" na área", Icon::Car), (" na mão", Icon::Gun), (" pelos ares", Icon::Waves)];
    if let Some(&(_, icon)) = by_end.iter().find(|e| text.ends_with(e.0)) {
        return (icon, Mood::Done);
    }
    if ["Chegamos", "Mapa revelado", "Tudo desligado", "Piloto automático desligado"].contains(&text) {
        return (Icon::Check, Mood::Done);
    }
    if text.ends_with("...") { (Icon::Clock, Mood::News) } else { (guess(text).unwrap_or(Icon::Bell), Mood::News) }
}

/// Os traços de um ícone.
pub fn strokes(icon: Icon) -> Vec<Vec<Point>> {
    let mut lines: Vec<Vec<Point>> = Vec::new();
    for shape in icon.art().split(';') {
        let mut line: Vec<Point> = Vec::new();
        // Pedaços unidos por "+" formam um traço só.
        for part in shape.split('+') {
            let mut words = part.split_whitespace();
            let kind = words.next().unwrap_or("");
            let n: Vec<f32> = words.filter_map(|w| w.parse().ok()).collect();
            match (kind, n.as_slice()) {
                ("c", &[x, y, r]) => line.extend(oval(x, y, r, r, 0.0, 360.0)),
                ("o", &[x, y, rx, ry, from, to]) => line.extend(oval(x, y, rx, ry, from, to)),
                ("d", &[x, y]) => line.extend([(x, y), (x + 0.01, y)]),
                (_, n) => line.extend(n.as_chunks::<2>().0.iter().map(|p| (p[0], p[1]))),
            }
            if kind == "z" {
                line.extend(line.first().copied());
            }
        }
        lines.push(line);
    }
    lines
}

fn oval(cx: f32, cy: f32, rx: f32, ry: f32, from: f32, to: f32) -> impl Iterator<Item = Point> {
    let n = ((to - from).abs() / 9.0).ceil().max(2.0) as usize;
    (0..=n).map(move |i| {
        let a = (from + (to - from) * i as f32 / n as f32).to_radians();
        (cx + rx * a.cos(), cy + ry * a.sin())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Um número a mais ou uma letra trocada sumiria com um traço sem avisar.
    #[test]
    fn every_drawing_is_well_written() {
        for &icon in Icon::ALL {
            for part in icon.art().split([';', '+']) {
                let words: Vec<&str> = part.split_whitespace().collect();
                let numbers = words[1..].iter().filter(|w| w.parse::<f32>().is_ok_and(|n| n.is_finite())).count();
                assert_eq!(numbers, words.len() - 1, "{icon:?}: {part}");
                let right = match words[0] {
                    "c" => numbers == 3,
                    "o" => numbers == 6,
                    "d" => numbers == 2,
                    "p" | "z" => numbers >= 2 && numbers % 2 == 0,
                    _ => false,
                };
                assert!(right, "{icon:?}: {part}");
            }
            let inside = |v: f32| (0.5..=23.5).contains(&v);
            assert!(strokes(icon).iter().flatten().all(|p| inside(p.0) && inside(p.1)), "{icon:?} passa da borda");
        }
    }

    /// Ícone de reserva (pasta, ponto, botões) é sinal de linha esquecida em `NAMES`.
    #[test]
    fn no_row_is_left_with_a_spare_icon() {
        let mut pages = vec![Page::Root];
        let (mut at, mut spare) = (0, Vec::new());
        while at < pages.len() {
            for item in pages[at].items() {
                if let Kind::Link(p) = item.kind && !pages.contains(&p) { pages.push(p) }
                let plain = matches!(of(&item), Some(Icon::Folder | Icon::Dot)) || (of(&item) == Some(Icon::Sliders) && item.label != "Aparência");
                if plain && !spare.contains(&item.label) { spare.push(item.label) }
            }
            at += 1;
        }
        assert!(spare.is_empty(), "{spare:#?}");
    }

    #[test]
    fn names_words_and_messages_find_their_icon() {
        assert_eq!(guess("Pneus à prova de bala"), Some(Icon::Bullet));
        assert_eq!(guess("Trocar de roupa"), Some(Icon::Shirt));
        assert_eq!(guess("Irmão"), None);
        assert_eq!(of_message("Não deu para criar: x"), (Icon::Warn, Mood::Trouble));
        assert_eq!(of_message("Pegassi Vitello na área"), (Icon::Car, Mood::Done));
        assert_eq!(of_message("Mudando a relação..."), (Icon::Clock, Mood::News));
        let mut names: Vec<&str> = NAMES.iter().map(|n| n.0).collect();
        names.sort_unstable();
        assert!(names.windows(2).all(|w| w[0] != w[1]), "rótulo repetido");
    }
}
