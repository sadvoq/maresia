<p align="center"><img src="imagens/banner.png" alt="Maresia" width="100%"></p>

<p align="center">
  <a href="https://discord.gg/xvZeXutg7U"><img src="imagens/botao-discord.svg" alt="Discord" width="200" height="48"></a>
  &nbsp;
  <a href="https://fluxer.gg/ivai1bRA"><img src="imagens/botao-fluxer.svg" alt="Fluxer" width="200" height="48"></a>
</p>

# Maresia

**English:** a story mode mod menu for GTA VI on Linux (PengVIn), made for the controller, with a photo of almost every vehicle beside the list. Windows beta through ViceHook. **[Download](https://github.com/sadvoq/maresia/releases/latest)** · [How to use](#english)

**Português:** menu de mods do modo história para GTA VI no Linux (PengVIn), feito para o controle, com a foto de quase todos os veículos ao lado da lista. Beta para Windows pelo ViceHook. **[Baixar](https://github.com/sadvoq/maresia/releases/latest)** · [Como usar](#português)

![Maresia](imagens/temas.png)

## Português

**Comunidade:** os servidores no Discord e no Fluxer são para tirar dúvidas, acompanhar as novidades e mandar ideias.

### Instalar

Ponha a pasta `maresia` do arquivo baixado na pasta de mods do PengVIn, ligue na aba Mods e abra o jogo de novo.

Menu de mods em português e inglês para GTA VI no PengVIn (Linux). Feito para a versão 1.0.2.1 do jogo.

### Abrir e usar

| Controle | Teclado | O que faz |
| --- | --- | --- |
| RB + setinha direita, LB + setinha direita ou RB + View | F6 | Abre e fecha. A ordem dos botões não importa |
| Setinhas | Setas | Anda no menu. Esquerda e direita mudam a opção ou pulam uma tela |
| A | Enter | Escolhe |
| B | Backspace | Volta |
| LB e RB (toque curto) | Page Up e Page Down | Passa para a categoria do lado |
| | F7 | Turbo no veículo |
| | F8 | Pulo do carro |

F6, F7 e F8 podem ser trocadas na aba Mods do PengVIn.

Voando: analógico esquerdo anda, RT sobe, LT desce e RB acelera (W A S D, espaço, Ctrl e Shift no teclado).

### Bom saber

- Treino, perfil criminal, relação, dinheiro e mapa revelado ficam salvos no jogo. Guarde uma cópia do save antes, se ele for importante.
- A carteira vai até 20 mil, o limite do jogo. O banco vai até o limite da sua parte da história.
- "Lembrar opções", em Aparência, liga de novo o que estava ligado. Voo e bagunça nunca voltam sozinhos.
- Não ligue o Cheat Menu junto: os dois mexem na velocidade a pé.

### Windows (beta)

O mesmo menu roda no Windows com o [ViceHook](https://github.com/0x000NULL/vicehook) 0.28.1 ou mais novo. **Ainda não foi testado no jogo de verdade no Windows**: conte o que achar nas Issues.

1. Instale o ViceHook e abra o jogo uma vez com ele.
2. Baixe `maresia-...-windows-vicehook.zip` e copie `Maresia.asi` e a pasta `Maresia` para a pasta onde está o `ViceHook.dll`.
3. Abra o jogo. F6 ou RB + setinha direita abre o menu. Se não abrir, veja o `ViceHook.log`, na mesma pasta.

Diferenças: com o menu aberto o jogo ainda recebe LB, RB, gatilhos e analógicos, porque o ViceHook só segura o direcional, A e B. As opções ficam em `%LOCALAPPDATA%\Maresia`.

### Fotos dos veículos

Ao escolher um veículo em Criar veículo, a foto dele aparece ao lado do menu. São as fotos que já vêm no seu jogo: ninguém precisa tirar nada, e elas não vão junto com o mod. No jogo 1.0.2.1, 279 dos 327 veículos têm foto; quase todos os que faltam são trens e reboques.

Para os que faltam, se quiser: vá a pé para um lugar aberto e plano e escolha Veículos > "Fotografar os que faltam". O mod cria cada um, fotografa e apaga. Abrir o menu para, e da próxima vez ele continua. Essas ficam na pasta de dados do mod, em `fotos`.

### Visual

- Português ou inglês em Aparência > Idioma / Language. Muda na hora. Na primeira vez, o menu segue o idioma do sistema.
- Quatro temas em Aparência > Cores, e "Hora do jogo", que troca sozinho: dia, pôr do sol e noite.
- Lado da tela e três tamanhos. Tudo é desenhado no tamanho exato da sua tela.
- `src/tinta.rs` é o motor de desenho, `src/cena.rs` pinta a paisagem do topo e `src/draw.rs` monta o menu, os avisos e o velocímetro.

### Compilar

Precisa do Rust e do código do PengVIn 0.3.1 numa pasta chamada `PengVIn`, ao lado desta.

`cargo build --release`, e copie `target/release/libmaresia.so` com o `mod.toml` para `~/.local/share/PengVIn/mods/maresia/`.
Os testes (`cargo test`) usam um jogo de mentira: não provam o que acontece no jogo.

## English

Maresia is a story mode menu for GTA VI on PengVIn (Linux), built around the controller. Made for game version 1.0.2.1. The menu is in English and Brazilian Portuguese.

**Community:** the Discord and Fluxer servers are for getting help, following the news and sharing ideas.

### Install

Put the `maresia` folder from the download in your PengVIn mods folder, switch it on in the Mods tab and start the game again.

### Controls

| Controller | Keyboard | What it does |
| --- | --- | --- |
| RB + D-pad right, LB + D-pad right or RB + View | F6 | Opens and closes the menu, in any order |
| D-pad | Arrow keys | Moves. Left and right change an option or jump a page |
| A | Enter | Selects |
| B | Backspace | Goes back |
| LB and RB (short tap) | Page Up and Page Down | Previous and next category |
| | F7 | Vehicle boost |
| | F8 | Vehicle jump |

F6, F7 and F8 can be changed in PengVIn's Mods tab.

Flying: left stick moves, RT goes up, LT goes down and RB speeds up (W A S D, Space, Ctrl and Shift on a keyboard).

### Good to know

- Change the language in Appearance > Idioma / Language. The first time, the menu follows your system language.
- Training, criminal profile, relationship, money and the revealed map are written to your save. Back it up first if it matters to you.
- The wallet holds up to 20,000, the game's own limit. The bank accepts up to the limit of your part of the story.
- Do not run it together with PengVIn's Cheat Menu: both change your speed on foot.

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

### Credits and license

Based on Kerosene (ACDevkit, MIT) and PengVIn (GPL-3.0-or-later). Full credits in [CREDITOS.md](CREDITOS.md). License: GPL-3.0-or-later.
