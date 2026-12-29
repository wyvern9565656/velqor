# Módulos de `app`

O `app.rs` guarda só o essencial: a struct `VelqorApp` (todo o estado), o `new`, o `theme`
e o laço do `eframe` (`update`). Todo o resto é `impl VelqorApp` espalhado em módulos
temáticos, todos com `use super::*;`.

| Módulo | O que tem |
|---|---|
| `player` | tocar/pausar, próxima/anterior, seek, volume, carregar áudio, duração |
| `library_ctl` | biblioteca local, histórico, curtidas, abrir/fechar ajustes |
| `yt_events` | `poll_yt` (eventos do YouTube Music), login do Google |
| `navigation` | trocar de página, abrir artista/álbum/playlist, enviar busca |
| `covers` | capas e imagens (pedido, decodificação, texturas) |
| `integrations` | MPRIS e Discord Rich Presence |
| `tick` | laço por frame |
| `visuals` | splash, cores dos painéis ("shell"), papel de parede |
| `header` | cabeçalho, barra de busca e dropdown de sugestões |
| `panels` | barra lateral, introdução da página, "tocando agora", rodapé |
| `home` · `search_page` · `browse` · `table` | páginas: início, resultados da busca, artista/álbum/playlist, tabela de faixas |
| `dock` · `transport` | fila/letras e barra de reprodução |
| `connect` | tela de conexão com o YouTube Music |
| `lifecycle` | abrir/fechar a janela, bandeja e carregamento em segundo plano |
| `personalize` | aba Personalizar dos ajustes |
| `settings_window` · `appearance` | janela de ajustes e a aba Aparência |
| `immersive` · `mpris_impl` · `wallpaper` · `widgets` · `helpers` · `types` · `settings` | já eram módulos próprios |

## Regras para não voltar ao arquivo gigante

- Código novo vai para o módulo do assunto; se não houver, crie um (`mod novo;` em `app.rs`).
- Método novo chamado de outro módulo: `pub(super) fn` (visível dentro de `app`).
- Passou de ~600 linhas num módulo? Divida por assunto, como foi feito aqui.
- Estado novo entra como campo em `VelqorApp` (e no `new`).

## Idiomas (PT / EN / ES)

Veja `src/i18n.rs`. O código segue escrito em português: texto de interface passa por
`tr("texto em português")` (tabela em `src/i18n_table.rs`) e mensagens com `format!`
usam `crate::tr_fmt!("pt", "en", "es", args…)`. O idioma fica em Ajustes › Idioma e a
troca vale na hora. Frase nova: escreva com `tr(...)` e acrescente uma linha na tabela
(sem linha, o texto aparece em português mesmo).
