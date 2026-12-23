//! As páginas que dependem do carro atual e da garagem, montadas com o que o motor já mediu.

use pengvin_mod::vehicles::Vehicle;

use crate::game::NONE;
use crate::menu::{Command as C, Item, Kind, Page};
use crate::oficina::{GROUPS, SLOTS, Show, fixed, part_name};
use crate::versoes::{self, VERSIONS};

fn run(label: &'static str, help: &'static str, c: C) -> Item {
    Item { label, help, kind: Kind::Run(c) }
}
fn link(label: &'static str, help: &'static str, page: Page) -> Item {
    Item { label, help, kind: Kind::Link(page) }
}
fn park() -> Item {
    run("Guardar o carro atual", "Com a cor e as peças de agora. São 20 vagas.", C::Park)
}

/// O que aparece sem carro medido.
pub fn fixed_items(page: Page) -> Vec<Item> {
    match page {
        Page::Workshop => {
            let helps = [
                "Motor, freios, câmbio, suspensão e mais.",
                "Aerofólio, para-choques, capô e o resto da lataria.",
                "Rodas, pneus, tamanho e altura.",
                "Estampas e adesivos.",
                "Neon, faróis e luzes extras.",
                "Película, bancos, volante e interior.",
            ];
            let mut items = vec![
                run("Tunar no máximo", "As melhores peças de desempenho que servem neste carro.", C::MaxTune),
                run("Voltar ao original", "Desfaz o que a oficina mudou. Depois de trocar a versão, volta só em parte.", C::Original),
                link("Blindagem", "Vidros, pneus e lataria. Nem todo carro aceita.", Page::Shield),
            ];
            items.extend(GROUPS.iter().zip(helps).enumerate().map(|(i, (g, help))| link(g, help, Page::PartGroup(i))));
            items
        }
        Page::Shield => vec![
            run("Blindar tudo", "Vidros, pneus, lataria e tanque.", C::Shield(3)),
            run("Vidros à prova de bala", "Troca os vidros do carro.", C::Shield(0)),
            run("Pneus à prova de bala", "Troca os pneus do carro.", C::Shield(1)),
            run("Lataria blindada", "A proteção mais forte do jogo.", C::Shield(2)),
            run("Tirar a blindagem", "Vidros, pneus e lataria como eram, e o tanque normal.", C::Shield(4)),
        ],
        Page::Versions => {
            vec![run("Próxima variação", "Troca pela próxima que o jogo tem para este carro.", C::NextVersion)]
        }
        Page::SpecialCars => (0..VERSIONS.len())
            .filter(|&i| !VERSIONS[i].common() && VERSIONS[i].name != "Outra versão")
            .map(|i| run(VERSIONS[i].name, "Cria na sua frente. Barco: olhe para a água.", C::SpawnVersion(i)))
            .collect(),
        Page::Garage => vec![park()],
        Page::Space(space) => vec![
            run("Criar este carro", "Com a cor e as peças que o jogo aceitar, sem rastreador.", C::SpawnParked(space)),
            run("Apagar da garagem", "Libera a vaga. Aperte duas vezes.", C::ClearSpace(space)),
        ],
        _ => vec![run("Ler as peças do carro", "Entre no carro que você quer mudar.", C::ReadParts)],
    }
}

/// `None`: a página não muda, ou ainda não há nada medido para ela.
pub fn live(page: Page, show: &Show, garage: &[(usize, &'static Vehicle)]) -> Option<Vec<Item>> {
    match page {
        Page::Garage => {
            let cars = garage.iter().map(|(i, v)| {
                link(fixed(format!("{}. {}", i + 1, v.name)), "Criar de novo ou apagar.", Page::Space(*i))
            });
            Some([park()].into_iter().chain(cars).collect())
        }
        _ if show.car == NONE => None,
        Page::Versions => {
            let mut items = fixed_items(page);
            items.extend(versoes::of(show.model).into_iter().map(|i| {
                run(VERSIONS[i].name, "Se precisar, troca o carro por um novo já nesta versão.", C::Version(i))
            }));
            Some(items)
        }
        Page::PartGroup(group) => {
            let shelves = SLOTS.iter().filter(|s| usize::from(s.2) == group);
            let items: Vec<Item> = shelves
                .filter(|s| show.slots.iter().any(|h| h.slot == s.0))
                .map(|s| link(s.1, "Só as peças que servem neste carro.", Page::PartSlot(s.0)))
                .collect();
            Some(if items.is_empty() {
                vec![run("Nada para este carro", "O jogo não tem peças deste tipo para ele.", C::ReadParts)]
            } else {
                items
            })
        }
        Page::PartSlot(slot) => {
            let shelf = show.slots.iter().find(|s| s.slot == slot)?;
            let first = run("Original", "Volta este encaixe ao que era.", C::Fit(slot, 0));
            let parts = shelf.parts.iter().enumerate().map(|(i, &item)| {
                let label = part_name(item).unwrap_or_else(|| fixed(format!("{} {}", crate::oficina::slot_name(slot), i + 1)));
                run(label, "Põe na hora. A primeira vez demora um pouco.", C::Fit(slot, item))
            });
            Some([first].into_iter().chain(parts).collect())
        }
        _ => None,
    }
}
