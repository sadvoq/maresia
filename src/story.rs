//! Treino, perfil criminal e relação: mudanças na história que levam alguns quadros.

use std::time::{Duration, Instant};

use pengvin_mod::Host;

use crate::character;
use crate::game::BUILD;
use crate::ponte::Natives;
use crate::training::{Training, top_level};

pub const LEADS: [&str; 2] = ["Jason", "Lucia"];
pub const PROFILES: [&str; 5] = ["Profissional", "Durão", "Violento", "Psicopata", "Sem volta"];
const SEARCH: Duration = Duration::from_secs(20);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    /// Força, fôlego e foco no máximo.
    Train(usize),
    Profile(usize, usize),
    Relationship(i32),
}

#[derive(Default)]
pub struct Story {
    training: Training,
    train: Option<(usize, Instant)>,
    grade: Option<(usize, i32, Instant)>,
}

impl Story {
    pub fn ask(&mut self, host: Host, ask: Ask) -> String {
        if host.title_timestamp() != BUILD {
            return "Só funciona na versão 1.0.2.1 do jogo".into();
        }
        let n = Natives(host);
        match ask {
            Ask::Train(who) => {
                self.train = Some((who, Instant::now()));
                format!("Treinando {}...", LEADS[who])
            }
            Ask::Profile(who, index) => match character::set_profile(&n, who, index) {
                Ok(()) => format!("{}: {}", LEADS[who], PROFILES[index]),
                Err(why) => why,
            },
            Ask::Relationship(points) => match character::set_relationship(host, &n, points) {
                Ok(object) => {
                    self.grade = Some((object, points, Instant::now()));
                    "Mudando a relação...".into()
                }
                Err(why) => why,
            },
        }
    }

    /// Termina o que `ask` começou; só na thread de script.
    pub fn tick(&mut self, host: Host) -> Option<String> {
        let n = Natives(host);
        if let Some((object, points, at)) = self.grade
            && at.elapsed() > Duration::from_millis(300)
        {
            self.grade = None;
            let done = character::set_relationship_grade(host, &n, object, points)
                && character::relationship(&n) == Some(points);
            return Some(
                if done { format!("Relação: {points} de 100") } else { "O jogo não mudou a relação".into() },
            );
        }
        let (who, since) = self.train?;
        self.training.tick(host, &n);
        if self.training.values(host, who).is_none() {
            if since.elapsed() < SEARCH {
                return None;
            }
            self.train = None;
            return Some("Treino indisponível agora".into());
        }
        self.train = None;
        for skill in 0..3 {
            let top = top_level(who, skill).min(3);
            if let Err(why) = self.training.set_level(host, &n, who, skill, top) {
                return Some(why.into());
            }
        }
        Some(format!("{} no máximo: força, fôlego e foco", LEADS[who]))
    }
}
