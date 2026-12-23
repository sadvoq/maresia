<p align="center"><img src="imagens/banner.png" alt="Maresia" width="100%"></p>

<p align="center">
  <a href="https://discord.gg/xvZeXutg7U"><img src="imagens/botao-discord.svg" alt="Discord" width="200" height="48"></a>
  &nbsp;
  <a href="https://fluxer.gg/ivai1bRA"><img src="imagens/botao-fluxer.svg" alt="Fluxer" width="200" height="48"></a>
</p>

# Maresia

**A story mode menu for GTA VI, made for the controller.** Linux (PengVIn), with a Windows beta (ViceHook). English and Portuguese.

**[Download](https://github.com/sadvoq/maresia/releases/latest)** · [English](#english) · [Português](#português)

![Maresia 3.0](imagens/highlights.png)

## English

### What it does

- **Movie director:** films your driving with automatic cuts, then gives the camera back.
- **Graded getaway:** lose the police and a card grades your escape, from D to S.
- **Race yourself:** set a start and a finish, then race the ghost of your best run.
- **Ready-made scenes:** ten setups with place, time, weather, car and people in one button. Save your own too.
- **Challenge of the day:** the same car and course for everyone, new every day, no internet needed.
- **Living chase, stunt retry and crash replay:** weather that builds with your stars, the same jump again, and your last crash in slow motion.
- **The essentials:** vehicles with photos, tuning, garage, weapons and parts, teleport, flying, free camera, bodyguards, people, animals, objects, weather and time.
- **Your menu:** ten animated themes (a Christmas one included), search, favorites, profiles and shortcuts.

The new features are together in **Highlights**, the second row of the menu.

![Graded getaway](imagens/getaway.png)

### Install

Put the `maresia` folder from the download in your PengVIn mods folder, switch it on in the Mods tab and start the game again. Made for PengVIn 0.3.1 and game version 1.0.2.1.

### Controls

| Controller | Keyboard | What it does |
| --- | --- | --- |
| RB + D-pad right, or RB + View | F6 | Opens and closes the menu |
| D-pad | Arrow keys | Moves. Left and right change an option or jump a page |
| A | Enter | Selects |
| B | Backspace | Goes back |
| X | | Search |
| Y | | Favorite. Hold it to set a shortcut |
| LB and RB (short tap) | Page Up and Page Down | Previous and next category |
| | F7 | Vehicle boost |
| | F8 | Vehicle jump |

F6, F7 and F8 can be changed in PengVIn's Mods tab. Flying: left stick moves, RT goes up, LT goes down and RB speeds up.

### Good to know

- **Story mode only.**
- 3.0 is a big update. It passes its automatic tests, but some new features still need more time in the real game. Tell us what you find in Issues or on Discord.
- Back up your save first. Money, training, criminal profile, relationship, custom weapon parts and the revealed map are written to it.
- Do not save the game while you are playing as someone else, and undo a scene before starting a mission.
- Do not run it together with PengVIn's Cheat Menu.

### Windows (beta)

The same menu runs on Windows with [ViceHook](https://github.com/0x000NULL/vicehook) 0.28.1 or newer. **It has not been tested in the real game on Windows yet**: please report what you find in Issues.

1. Install ViceHook and start the game with it once.
2. Download `maresia-...-windows-vicehook.zip` and copy `Maresia.asi` and the `Maresia` folder next to `ViceHook.dll`.
3. Start the game. F6 or RB + D-pad right opens the menu. If it does not, look at `ViceHook.log` in the same folder.

Differences: while the menu is open the game still gets LB, RB, the triggers and the sticks, because ViceHook only holds back the D-pad, A and B. Settings are kept in `%LOCALAPPDATA%\Maresia`.

### Vehicle photos

When you pick a vehicle to spawn, its photo shows beside the menu. These are the pictures already in your own game: you do not have to take any, and none ship with the mod. In game version 1.0.2.1, 279 of the 327 vehicles have one; nearly all the others are trains and trailers.

For the missing ones, if you want them, stand on foot somewhere open and flat and choose Vehicles > "Photograph the missing ones". The mod spawns, photographs and removes each one. Opening the menu stops it, and the next run carries on. These are kept in the mod's data folder, in `fotos`.

### Build

You need Rust and the PengVIn 0.3.1 source in a folder called `PengVIn` next to this one. Run `cargo build --release`.

For Windows, apply `windows/pengvin.patch` to that PengVIn folder (`patch -p1`), then run `cargo build --release --target x86_64-pc-windows-gnu` inside `windows` and rename `maresia_windows.dll` to `Maresia.asi`. `cargo test` there runs the whole mod against a fake ViceHook.

## Português

**Um menu do modo história para o GTA VI, feito para o controle.** Linux (PengVIn), com beta para Windows (ViceHook).

![Maresia 3.0](imagens/destaques.png)

### O que ele faz

- **Diretor de cinema:** filma você dirigindo, com cortes automáticos, e devolve a câmera.
- **Fuga com nota:** despiste a polícia e um cartão dá a nota da fuga, de D a S.
- **Corrida contra você:** marque largada e chegada e corra contra o fantasma da sua melhor volta.
- **Cenas prontas:** dez montagens com lugar, hora, clima, carro e gente num botão só. Dá para guardar as suas.
- **Desafio do dia:** o mesmo carro e percurso para todo mundo, novo a cada dia, sem internet.
- **Perseguição viva, dublê e reprise:** o clima piora com as estrelas, o mesmo salto de novo e a última batida em câmera lenta.
- **O essencial:** veículos com foto, oficina, garagem, armas e peças, teleporte, voo, câmera livre, guarda-costas, pessoas, animais, objetos, clima e hora.
- **Do seu jeito:** dez temas animados (com um de Natal), busca, favoritos, perfis e atalhos.

As novidades ficam juntas em **Destaques**, a segunda linha do menu.

### Instalar

Ponha a pasta `maresia` do arquivo baixado na pasta de mods do PengVIn, ligue na aba Mods e abra o jogo de novo. Feito para o PengVIn 0.3.1 e a versão 1.0.2.1 do jogo.

### Controles

| Controle | Teclado | O que faz |
| --- | --- | --- |
| RB + setinha direita, ou RB + View | F6 | Abre e fecha o menu |
| Setinhas | Setas | Anda no menu. Esquerda e direita mudam a opção ou pulam uma tela |
| A | Enter | Escolhe |
| B | Backspace | Volta |
| X | | Busca |
| Y | | Favorito. Segure para criar um atalho |
| LB e RB (toque curto) | Page Up e Page Down | Passa para a categoria do lado |
| | F7 | Turbo no veículo |
| | F8 | Pulo do carro |

F6, F7 e F8 podem ser trocadas na aba Mods do PengVIn. Voando: analógico esquerdo anda, RT sobe, LT desce e RB acelera.

### Bom saber

- **Só modo história.**
- A 3.0 é uma atualização grande. Ela passa nos testes automáticos, mas algumas novidades ainda precisam de mais tempo no jogo de verdade. Conte o que achar nas Issues ou no Discord.
- Guarde uma cópia do save antes. Dinheiro, treino, perfil criminal, relação, peças de arma e mapa revelado ficam gravados nele.
- Não salve o jogo enquanto estiver no corpo de outra pessoa, e desfaça a cena antes de começar uma missão.
- Não ligue o Cheat Menu do PengVIn junto.

### Windows (beta)

O mesmo menu roda no Windows com o [ViceHook](https://github.com/0x000NULL/vicehook) 0.28.1 ou mais novo. **Ainda não foi testado no jogo de verdade no Windows**: conte o que achar nas Issues.

1. Instale o ViceHook e abra o jogo uma vez com ele.
2. Baixe `maresia-...-windows-vicehook.zip` e copie `Maresia.asi` e a pasta `Maresia` para a pasta onde está o `ViceHook.dll`.
3. Abra o jogo. F6 ou RB + setinha direita abre o menu. Se não abrir, veja o `ViceHook.log`, na mesma pasta.

Diferenças: com o menu aberto o jogo ainda recebe LB, RB, gatilhos e analógicos, porque o ViceHook só segura o direcional, A e B. As opções ficam em `%LOCALAPPDATA%\Maresia`.

### Fotos dos veículos

Ao escolher um veículo em Criar veículo, a foto dele aparece ao lado do menu. São as fotos que já vêm no seu jogo: ninguém precisa tirar nada, e elas não vão junto com o mod. No jogo 1.0.2.1, 279 dos 327 veículos têm foto; quase todos os que faltam são trens e reboques.

Para os que faltam, se quiser: vá a pé para um lugar aberto e plano e escolha Veículos > "Fotografar os que faltam". O mod cria cada um, fotografa e apaga. Abrir o menu para, e da próxima vez ele continua. Essas ficam na pasta de dados do mod, em `fotos`.

### Compilar

Precisa do Rust e do código do PengVIn 0.3.1 numa pasta chamada `PengVIn`, ao lado desta.

`cargo build --release`, e copie `target/release/libmaresia.so` com o `mod.toml` para `~/.local/share/PengVIn/mods/maresia/`.
Os testes (`cargo test`) usam um jogo de mentira: não provam o que acontece no jogo.

## Credits and license

Based on Kerosene (ACDevkit, MIT) and PengVIn (GPL-3.0-or-later). Full credits in [CREDITOS.md](CREDITOS.md). License: GPL-3.0-or-later.
