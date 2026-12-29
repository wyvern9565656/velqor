# Velqor

Player de música para desktop Linux, feito em Rust com `eframe`/`egui`. Junta a sua **biblioteca local** e o **YouTube Music** na mesma interface, com equalizador, visualizador de espectro, letras, playlists, estatísticas de escuta e integração com o desktop (MPRIS e Discord).

> O Velqor é um projeto independente, sem vínculo com o YouTube ou o Google. A integração usa APIs não oficiais, que podem mudar e parar de funcionar sem aviso.

## Capturas de tela

### Tela inicial (Início)

![Tela inicial](assets/screenshots/inicio.png)

Página inicial do app: saudação, atalhos rápidos (busca, biblioteca, curtidas, playlists), faixas tocadas recentemente e a barra de reprodução fixa na parte inferior, com visualizador de espectro e controles.

### Biblioteca

![Biblioteca](assets/screenshots/biblioteca.png)

Toda a biblioteca local unificada com o YouTube Music: capa da faixa em destaque (tocando agora), metadados (formato, taxa de amostragem, fonte) e tabela de faixas com título, artista, álbum e duração.

### Músicas curtidas

![Músicas curtidas](assets/screenshots/curtidas.png)

Lista de faixas curtidas (locais e do YouTube Music) com capa, título, artista, álbum e duração; a capa da playlist em mosaico e a faixa atual em destaque na barra inferior.

### Aparência (ajustes)

![Aparência](assets/screenshots/aparencia.png)

Aba de aparência: cor de destaque com seletor, presets, modo vidro com opacidade, cor de fundo, pré-visualização ao vivo e papel de parede (PNG, JPG, WebP ou GIF, inclusive animado).

### Pastas da biblioteca (ajustes)

![Pastas da biblioteca](assets/screenshots/biblioteca-pastas.png)

Aba de biblioteca: pastas monitoradas, contagem de faixas, adição por arrastar e soltar ou colando o caminho, e formatos suportados.

### Equalizador (ajustes)

![Equalizador](assets/screenshots/equalizador.webp)

Equalizador de 10 bandas (31 Hz a 16 kHz) com presets (Plano, Graves, Rock, Pop, Voz, Eletrônico), normalização de volume e opção de minimizar ao fechar.

### Áudio (ajustes)

![Áudio](assets/screenshots/audio.webp)

Saída de áudio, volume do player, velocidade de reprodução (0,5x a 2x) e timer de sono (15/30/45/60 min).

### Cache offline (ajustes)

![Cache offline](assets/screenshots/cache.webp)

Cache opcional (desligado por padrão): uso atual, limite configurável (512 MB a 20 GB ou personalizado) e remoção de faixas menos ouvidas ao encher.

### Atalhos (ajustes)

![Atalhos](assets/screenshots/atalhos.webp)

Teclas de atalho configuráveis: tocar/pausar, faixa anterior/próxima, busca, abrir/fechar ajustes.

## Sumário

- [Funcionalidades](#funcionalidades)
- [Instalação](#instalação)
- [Compilando do código-fonte](#compilando-do-código-fonte)
- [Como usar](#como-usar)
- [Onde os dados ficam](#onde-os-dados-ficam)
- [Arquitetura e módulos](#arquitetura-e-módulos)
- [Desenvolvimento](#desenvolvimento)
- [Licença](#licença)

## Funcionalidades

### Biblioteca local

- Formatos: MP3, FLAC, WAV, OGG, M4A, AAC e Opus.
- Leitura de tags e capas embutidas; sem tags, usa o nome do arquivo.
- Índice em SQLite: só arquivos novos ou modificados têm as tags relidas.
- As pastas são observadas, e a lista se atualiza quando arquivos aparecem, somem ou mudam.
- Pastas podem ser adicionadas arrastando-as para a janela.

### YouTube Music

- Busca com sugestões, separada em músicas, artistas, álbuns e playlists. Os resultados da sua biblioteca aparecem junto.
- Páginas de artista (populares, álbuns, singles, playlists e relacionados), álbum e playlist.
- Rádio do artista.
- Com a conta conectada: curtidas, histórico, curtir faixas, salvar álbuns e playlists e seguir artistas.
- Comentários da faixa atual.
- A reprodução começa enquanto o download ainda está em andamento.
- **Baixar faixa** salva o áudio em uma pasta `Velqor` dentro da sua pasta de músicas.

### Cache offline

- Opcional e **desligado por padrão**.
- Limite configurável: de 512 MB a 20 GB, ou um valor personalizado (mínimo de 64 MB).
- Quando enche, pode remover as faixas usadas há mais tempo ou parar de guardar novas.
- As faixas guardadas aparecem na página **Offline**.

### Reprodução e áudio

- Fila com reordenação e remoção de faixas.
- Modo aleatório e repetição (desligada, fila ou faixa).
- Velocidade de 0,5x a 2x.
- Equalizador de 10 bandas (31 Hz a 16 kHz), com os presets Plano, Graves, Rock, Pop, Voz e Eletrônico.
- Normalização de volume.
- Timer de sono de 15, 30, 45 ou 60 minutos.
- Visualizador de espectro em tempo real, que reflete o som já equalizado.
- O app reabre na última faixa tocada.

### Letras

- Faixas do YouTube: busca a letra da faixa.
- Arquivos locais: lê um `.lrc` ou `.txt` com o mesmo nome, na mesma pasta.
- Letras com marcação de tempo (LRC) destacam a linha atual.

### Organização e estatísticas

- Playlists próprias, sem precisar de conta, com capa em mosaico.
- Curtidas e histórico.
- Menu de clique direito: tocar em seguida, adicionar à fila ou a uma playlist, ir ao artista ou álbum, copiar link ou caminho e baixar.
- Página de estatísticas com gráfico de pizza por artista, faixa ou álbum, nos últimos 7 dias, 30 dias ou desde o início. Uma reprodução conta após 30 segundos (ou metade, em faixas curtas).

### Aparência

- Cor de destaque e cor de fundo, com presets e seletor de cor.
- Modo vidro com opacidade ajustável.
- Papel de parede em PNG, JPG, WebP ou GIF (inclusive animado), também por arrastar e soltar.
- Cores da interface que acompanham a capa da faixa.
- Animação de abertura (curta, completa ou desligada).
- Estilos de painel: degradê, vidro (com cor própria), sólido, contorno e AMOLED.
- Fonte do sistema, cor do texto, arredondamento dos cantos e escala da interface.

### Idiomas

- Interface em português, inglês e espanhol.
- Troca em **Ajustes › Idioma**, valendo na hora; na primeira execução o app segue o idioma do sistema.
- Textos que vêm do YouTube Music mudam de idioma ao reiniciar o Velqor.

### Integração com o sistema

- **MPRIS:** controle por teclas de mídia, `playerctl`, Waybar e outros widgets.
- **Discord Rich Presence:** faixa, capa e tempo, quando o Discord para desktop está aberto.
- Ao fechar: ir para a bandeja (StatusNotifierItem), minimizar ou encerrar. Na bandeja não há janela, só o player. Abrir o Velqor de novo traz a mesma instância.
- Qualidade do áudio do YouTube Music: baixa, média ou alta.
- Efeitos: bass boost, slowed, reverb, slowed + reverb e nightcore.
- No GNOME, o ícone da bandeja precisa da extensão AppIndicator; no Waybar, do módulo `tray`.

## Instalação

Na [página de releases](https://github.com/wyvern9565656/velqor/releases/latest) há dois binários para Linux x86_64:

- `velqor-linux-x86_64` — o player.
- `velqor-login-linux-x86_64` — a janela de login com Google.

Baixe os dois e deixe na mesma pasta se quiser usar o login com Google; o player procura o `velqor-login` ao lado dele. Se só for ouvir música ou importar cookies do navegador, basta o `velqor`.

```sh
chmod +x velqor-linux-x86_64 velqor-login-linux-x86_64
./velqor-linux-x86_64
```

> **Login com Google:** o `velqor-login` é um binário separado de propósito: usa uma WebView (webkit2gtk) para abrir a página do Google e capturar os cookies da sessão, uma dependência pesada que só é necessária nessa etapa. Manter o login fora do player mantém o `velqor` menor e sem exigir webkit2gtk para quem só ouve música ou importa cookies do navegador. Sem ele, ainda é possível importar a sessão do navegador ou colar os cookies.

O `ffmpeg` é usado como alternativa quando o YouTube não oferece o áudio direto, então é recomendado tê-lo instalado.

## Compilando do código-fonte

O Velqor é Rust puro e compila em qualquer distribuição Linux que tenha um Rust recente e as bibliotecas nativas de áudio, janela e WebView. Os nomes dos pacotes mudam de distro para distro; abaixo estão as receitas mais comuns (e qualquer derivado delas, como Manjaro, Garuda, Linux Mint, Pop!_OS etc.).

**Arch e derivados (EndeavourOS, Manjaro, Garuda…)**

```sh
sudo pacman -S --needed base-devel alsa-lib libx11 wayland libxkbcommon gtk3 webkit2gtk-4.1 dbus openssl ffmpeg
```

**Fedora**

```sh
sudo dnf install gcc gcc-c++ make pkgconf-pkg-config alsa-lib-devel libX11-devel wayland-devel \
  libxkbcommon-devel gtk3-devel webkit2gtk4.1-devel dbus-devel openssl-devel fontconfig-devel ffmpeg-free
```

O `ffmpeg-free` já vem nos repositórios do Fedora; se quiser o pacote completo, instale `ffmpeg` pelo RPM Fusion.

**Debian / Ubuntu**

```sh
sudo apt install build-essential pkg-config libasound2-dev libx11-dev libwayland-dev \
  libxkbcommon-dev libgtk-3-dev libwebkit2gtk-4.1-dev libdbus-1-dev libssl-dev ffmpeg
```

> Nas outras distros, procure os pacotes equivalentes de desenvolvimento (`alsa-lib`, `libX11`, `wayland`, `libxkbcommon`, `gtk3`, `webkit2gtk-4.1`, `dbus`, `openssl`, `fontconfig`) e o `pkg-config`. O `wry`/`tao` são compilados junto mesmo para gerar só o `velqor`, então `gtk3` e `webkit2gtk-4.1` são necessários na compilação; em contrapartida, o binário `velqor` pronto não precisa do webkit2gtk em tempo de execução.

Depois:

```sh
git clone https://github.com/wyvern9565656/velqor.git
cd velqor
cargo build --release
./target/release/velqor
```

A compilação gera `velqor` e `velqor-login` em `target/release/`.

## Como usar

1. Abra **Ajustes** (`F3`) e adicione suas pastas de música em **Biblioteca**, ou arraste uma pasta para a janela.
2. Para usar sua conta, escolha **Conectar YouTube Music**. Há três formas:
   - **Conectar com Google**, em uma janela própria;
   - **Importar do navegador** (Brave, Chrome, Chromium ou Firefox);
   - colar os cookies ou um `cookies.txt`.
3. Digite na busca e pressione `Enter` para pesquisar no YouTube Music.

> Cookies dão acesso à sua conta. Nunca os compartilhe nem os envie junto de um relato de erro.

### Atalhos

| Ação | Tecla |
|---|---|
| Tocar / pausar | `Espaço` |
| Faixa anterior | `←` |
| Próxima faixa | `→` |
| Buscar | `Ctrl` + `F` |
| Abrir ajustes | `F3` |
| Fechar ajustes | `Esc` |

## Onde os dados ficam

Caminhos padrão no Linux:

| Local | Conteúdo |
|---|---|
| `~/.config/velqor/` | Ajustes, playlists, histórico, curtidas, estatísticas, índice da biblioteca (`library.db`) e índice do cache |
| `~/.local/share/velqor/` | Áudio em cache, capas e dados da sessão do YouTube |

Os arquivos JSON são gravados de forma atômica e têm até três backups (`.bak1` a `.bak3`). Se um deles corromper, o app guarda uma cópia `.corrupt` e tenta recuperar pelo backup.

## Arquitetura e módulos

A interface (`app`) guarda o estado geral e conversa com serviços separados: o áudio, o YouTube Music (comandos e eventos assíncronos), o Discord (thread própria) e o MPRIS.

```
arquivo ou stream → decodificador → equalizador (dsp) → analisador de espectro → saída
```

### Entrada e interface

| Módulo | Responsabilidade |
|---|---|
| `main.rs` | Ponto de entrada, janela e opções de linha de comando |
| `app.rs` | Estado central (`VelqorApp`), `new`, tema e laço do `eframe` |
| `app/player.rs` | Tocar/pausar, próxima/anterior, seek, volume e carregamento de áudio |
| `app/library_ctl.rs` | Biblioteca local, histórico, curtidas e abrir/fechar ajustes |
| `app/yt_events.rs` | Eventos do YouTube Music e login do Google |
| `app/navigation.rs` | Troca de páginas e abertura de artista, álbum e playlist |
| `app/covers.rs` | Capas e imagens (pedido, decodificação, texturas) |
| `app/integrations.rs` | MPRIS e Discord Rich Presence |
| `app/tick.rs` | Laço por frame |
| `app/visuals.rs` | Splash, cores dos painéis e papel de parede |
| `app/header.rs` | Cabeçalho, barra de busca e sugestões |
| `app/panels.rs` | Barra lateral, introdução da página, "tocando agora" e rodapé |
| `app/home.rs` · `search_page.rs` · `browse.rs` · `table.rs` | Páginas: início, busca, artista/álbum/playlist e tabela de faixas |
| `app/dock.rs` · `transport.rs` | Fila/letras e barra de reprodução |
| `app/connect.rs` | Tela de conexão com o YouTube Music |
| `app/settings_window.rs` · `appearance.rs` · `language_tab.rs` | Janela de ajustes e abas Aparência e Idioma |
| `app/types.rs` | Páginas, abas e tipos da interface |
| `app/widgets.rs` | Lista de faixas e formatação de tempo e números |
| `app/helpers.rs` | Saudação, faixas recentes e letras locais |
| `app/settings.rs` | Aba de atalhos |
| `app/wallpaper.rs` | Carregamento e animação do papel de parede |
| `app/mpris_impl.rs` | Liga os comandos MPRIS às ações do player |
| `ui.rs` | Tema, cores, fontes e componentes de desenho |
| `paint.rs` | Capas, cartões, títulos de seção e esqueleto de carregamento da busca |
| `context.rs` | Menu de clique direito e download de faixas |
| `splash.rs` | Animação de abertura |
| `i18n.rs` | Traduções da interface (pt/en/es) e detecção do idioma do sistema |
| `i18n_table.rs` | Tabela de frases traduzidas usada por `tr()` |

### Reprodução e áudio

| Módulo | Responsabilidade |
|---|---|
| `playback.rs` | Faixa atual, play/pause e posição, separados da interface |
| `audio.rs` | Player (`rodio`), leitura de arquivo em download e FFT |
| `dsp.rs` | Filtros do equalizador e normalização |
| `eq.rs` | Tela do equalizador |

### Biblioteca e dados

| Módulo | Responsabilidade |
|---|---|
| `model.rs` | Estruturas principais: faixa, ajustes, álbum, artista, playlist |
| `library.rs` | Varredura de pastas, tags e capas |
| `index.rs` | Índice SQLite incremental |
| `watch.rs` | Observação das pastas |
| `storage.rs` | Leitura e gravação dos JSON, com backups |
| `playlists.rs` | Playlists do usuário e edição da fila |
| `stats.rs` | Registro de escuta e página de estatísticas |
| `cache.rs` | Cache de áudio offline e sua tela de ajustes |
| `cover.rs` | Processamento de capas e cor dominante |
| `lyrics.rs` | Leitura de letras simples e LRC |

### Integrações

| Módulo | Responsabilidade |
|---|---|
| `ytmusic.rs` | Busca (consultas em paralelo e sugestões rápidas), navegação, conta e streaming (via `rustypipe`) |
| `ytwrite.rs` | Curtir, salvar e seguir na conta |
| `bin/velqor-login.rs` | Janela de login (WebView) que captura a sessão |
| `discord.rs` | Rich Presence via IPC local |
| `mpris.rs` | Interface MPRIS |

### Diagnóstico

| Módulo | Responsabilidade |
|---|---|
| `bench.rs` | Medições de inicialização, memória e visualizador |

## Desenvolvimento

```sh
cargo test                                   # testes
./target/release/velqor --bench              # tempos de inicialização e memória, sem abrir a janela
./target/release/velqor --bench-spectrum     # custo por frame do visualizador
```

## Licença

GPL-3.0 — veja [LICENSE](LICENSE). A fonte Outfit, incluída em `assets/fonts/`, segue a licença [OFL](assets/fonts/OFL.txt).
