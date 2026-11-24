# Teste de porte do WacOS para Rust

Avaliação feita em 24/11/2026, no branch `claude/rust-port-teste-23da8b`. **Nada disto entra nas builds:**
`build.cmd`, `tools\publicar.ps1`, `bin\` e o C++ em `src\` não foram alterados, e nenhum script de build conhece
a pasta `rust-teste\`.

## Resumo

- Portar para Rust **é viável**: todas as APIs que o WacOS usa existem no crate `windows` da Microsoft (Win32,
  COM, Direct2D, DirectWrite, DirectComposition, WIC, D3D11 e as projeções WinRT, inclusive
  `Windows.Graphics.Capture`, `Windows.UI.Composition`, GSMTC e `UserNotificationListener`).
- O ganho real seria **segurança de memória e menos vazamentos de COM** (o `Release` fica automático). O desenho em
  si (D2D/DWrite) fica praticamente uma tradução linha a linha: a prova de conceito mostra isso.
- O custo é grande: são **~96 mil linhas de C++**, cheias de estado global (`g_*`), callbacks do Win32 e 130
  `std::thread` que passam objetos COM entre threads. Em Rust isso exige reorganizar (o compilador recusa mandar
  objetos COM não ágeis para outra thread). Estimativa: **6 a 9 meses de uma pessoa** para o porte completo, ou
  bem menos se só os apps forem portados.
- **Recomendação:** não reescrever tudo de uma vez. Se for seguir, começar por uma crate comum e pelos apps
  pequenos (Relógio, Time Machine, Calendário...), deixar o Shell para depois e **nunca trocar a
  `WacOSGancho.dll`** (explicação abaixo).

## 1. Tamanho e estrutura do código

| Pasta | Arquivos | Linhas | O que é |
|---|---:|---:|---|
| `src/shell` | 64 | 46 789 | O Shell: Dock, barra de menus, Central de Controle, Ilha, Mission Control, Launchpad, notificações, vidro |
| `src/finder` | 15 | 11 230 | Finder (e `gfx/shadow/textfield/tahoe.cpp`, usados também pelo Ajustes, Notas e Monitor) |
| `src/ajustes` | 5 | 6 222 | Ajustes do Sistema |
| `src/notas` | 4 | 4 778 | Notas |
| `src/janelas` | 3 | 4 380 | `WacOSWindow.dll` (barra de título do Mac nos outros programas) e a carregadora `WacOSGancho.dll` |
| `src/comum` | 24 | 3 617 (+ ~1,3 MB de traduções `.inc`) | Peças comuns: ajustes.txt, idioma, squircle, sombra, símbolos, vidro, Siri... |
| Apps menores (16) | 18 | ~16 000 | Calculadora 2 142, Captura 1 838, Monitor 1 687, Setup 1 496, Preview 1 132, Terminal 984, Calendário 886... |
| `src/menu`, `src/dialogo`, `src/tools`, `src/titulos` | 9 | ~3 200 | Menu de contexto, diálogo de abrir/salvar, ferramentas de teste |
| **Total** | | **~96 400** | 26 executáveis e DLLs (32 e 64 bits) |

### APIs do Windows usadas (contagem no `src/`)

| API | Arquivos | Ocorrências | Em Rust (crate `windows`) |
|---|---:|---:|---|
| Direct2D (`ID2D1*`) | 78 | 1 457 | Igual, tradução direta (ver `barra/src/desenho.rs`) |
| DirectWrite (`IDWrite*`) | 64 | 458 | Igual |
| COM genérico (`CoCreateInstance`) | 52 | 111 | Igual, com `Release` automático |
| `DwmSetWindowAttribute` / `DwmExtendFrame` | 36 / 8 | 157 | Igual |
| `IShellItem` e Shell COM | 28 | 80 | Igual |
| WIC (`IWICImagingFactory`) | 28 | 43 | Igual |
| WinRT (`winrt::`) | 17 | 271 | Projeções geradas; `async` vira `.get()` ou `.await` |
| DirectComposition (`IDComposition*`) | 11 | 106 | Igual |
| `SetWinEventHook` / `SetWindowsHookEx` | 21 / 8 | 48 | Igual; os callbacks viram `extern "system" fn` |
| `SetWindowCompositionAttribute` (não documentada) | 7 | 7 | `GetProcAddress` + `transmute`, como hoje |
| `IPolicyConfig` (não documentada) | 3 | 3 | Declarar à mão com `#[interface]` |
| Efeitos de composição próprios (`winrt::implements<…IGraphicsEffectD2D1Interop>` no `backdrop.cpp`) | 1 | — | `#[implement]` do crate `windows` (funciona, é mais verboso) |
| `Windows.Graphics.Capture`, GSMTC, notificações | 3 / 3 / 2 | — | Projeções WinRT prontas |
| Ganchos de IAT (`PatchIat`) e de vtable do Chrome (`GetBrowserLayoutParams`) | 1 | — | Só com `unsafe` e ponteiros crus: nenhum ganho |

## 2. A prova de conceito (`rust-teste/`)

Duas crates num workspace próprio:

### `barra/` — a barra de menus em Direct2D
- `src/ajustes.rs`: porte do `ajarq` (`src/comum/ajustes_arquivo.h`). Lê `%APPDATA%\Shell\ajustes.txt` com as
  mesmas regras (BOM, `#`, linha sem `=`, espaços no fim), sem o limite de linha do `fgetws` e com a gravação
  atômica `.tmp` + troca. Tem 3 testes (`cargo test`), que gravam só numa pasta temporária.
- `src/desenho.rs`: o `Render` da barra (`src/shell/menubar.cpp`) com as mesmas medidas e cores: 26 pt de altura,
  o logo de quatro quadradinhos (`DrawLogo`), nome do app em negrito, menus, a Central de Controle (`DrawCC`) e o
  relógio em pt-BR; fonte na mesma ordem do `ui::Init` (SF Pro Text, Inter, Segoe UI Variable, Segoe UI); Liquid
  Glass sem fundo, `barra_fundo` e a barra translúcida do Leopard (248 → 204, Lucida Sans Unicode 14).
- `src/main.rs`: `--foto saida.bmp` desenha **fora da tela** (bitmap WIC) e grava a imagem, sem abrir janela;
  `--janela` abre uma janela comum (não é barra do sistema, não reserva espaço). Só **lê** o ajustes.txt; não fala
  com o Shell, não põe ganchos, não usa `SendInput`.

Comparação direta (C++ → Rust), o `DrawLogo`:

```cpp
rt->FillRoundedRectangle(D2D1::RoundedRect(D2D1::RectF(x, y, x + s, y + s), 1.5f, 1.5f), br);
```
```rust
let rr = D2D1_ROUNDED_RECT { rect: ret(x, y, x + s, y + s), radiusX: 1.5, radiusY: 1.5 };
rt.FillRoundedRectangle(&rr, br);
```

### `gancho/` — a carregadora `WacOSGancho.dll` sem CRT
Porte de `src/janelas/gancho.cpp` em `#![no_std]` com `windows-sys`: mesmo mapa (`Local\WacOSGanchoMapa1`), mesma
troca pelo `gen`, mesmos parâmetros de ligação (`/NODEFAULTLIB /ENTRY:DllMain /Brepro`, no `build.rs`). Precisou
de `memcpy`/`memset` próprios (sem CRT o LLVM não tem de onde tirá-los) e de um código sem nenhum caminho de pânico.
**Ela não é instalada nem registrada**: serve só para mostrar que dá.

> Mas atenção: a carregadora real **não deve ser trocada nunca** — cada binário diferente ocupa outro lugar na
> tabela de ~32 DLLs de gancho do Windows (ver o comentário no `gancho.cpp`). Num porte de verdade ela **fica em
> C++** do jeito que está; a `WacOSWindow.dll` nova (Rust) seria carregada por ela com `LoadLibrary`, sem custo.

### Situação da compilação
**Ainda não compilado.** O Rust não está instalado neste PC (nem `rustup`, nem `cargo`), e instalar envolve baixar o
`rustup-init.exe` de `static.rust-lang.org` — isso fica para o usuário autorizar. O código foi escrito contra o
`windows` 0.58 e o `windows-sys` 0.59; é provável que a primeira compilação peça pequenos ajustes de assinatura.
Para compilar e testar sem mexer em nada do WacOS:

```powershell
cd rust-teste
cargo test -p wacos-barra-teste
cargo run --release -p wacos-barra-teste -- --foto barra.bmp --largura 1512 --escala 2
cargo build --release -p wacos-gancho-teste
```

O Build Tools 2022 que o `build.cmd` já usa basta como ligador (`link.exe`); o Rust precisa do alvo
`x86_64-pc-windows-msvc` (e `i686-pc-windows-msvc` para as DLLs de 32 bits).

## 3. O que portaria bem

- **Todo o desenho D2D/DWrite/WIC** (1 900 ocorrências): tradução quase mecânica, e os vazamentos de `Release`
  esquecido desaparecem.
- **Apps independentes** (Relógio, Time Machine, Calendário, Contatos, Clima, Lembretes, Música, QuickTime,
  TextEdit, Fotos, Preview, Terminal, Calculadora): cada um é um `main.cpp` de 270 a 2 100 linhas, com pouco
  estado compartilhado — o melhor lugar para começar.
- **Leitura/gravação de arquivos** (ajustes.txt, dock.txt, mesa.txt): `String` sem limite de linha e `rename`
  atômico já resolvem as duas armadilhas que o `ajustes_arquivo.h` corrige à mão.
- **WinRT**: as projeções do crate `windows` cobrem GSMTC, notificações, captura e Composition; o `co_await` vira
  `.await` ou `.get()`.
- **Traduções**: os 12 `idioma_*.inc` podem virar uma tabela gerada no `build.rs`.

## 4. O que é arriscado

| Risco | Por quê | O que fazer |
|---|---|---|
| **DLL injetada em outros processos** (`WacOSWindow.dll`, 64 e 32 bits) | Roda dentro do Chrome, Explorer, Office... Em Rust, qualquer `unwrap`, índice fora do limite ou estouro vira pânico; com `panic=abort` (obrigatório: desde o Rust 1.81 um pânico que atravessa `extern "system"` aborta) o **app do usuário fecha**. Os ganchos de IAT e de vtable do Chrome são `unsafe` puro, sem ganho nenhum. | Portar por último (ou nunca). Se portar: `catch_unwind` em toda entrada, proibir `unwrap`/índices (clippy `indexing_slicing`, `unwrap_used`), testar na VM. |
| **A carregadora `WacOSGancho.dll`** | Trocar o binário gasta lugar na tabela de ganchos (erro 126 de novo). | **Não portar.** Fica em C++, idêntica. |
| **Exportações de 32 bits** | O C++ precisa de `/EXPORT:GetMsgProc=_GetMsgProc@12`; em `i686` o Rust pode exportar o nome decorado. | Passar o mesmo `/EXPORT` como `link-arg` e conferir com `dumpbin /exports`. |
| **Antivírus** | Já houve falso positivo com a carregadora em C++ (24/11/2026). Binários Rust são menos comuns e têm histórico próprio de falsos positivos no Defender, ainda mais numa DLL pequena que entra por `SetWindowsHookEx`. | Informação de versão em todo binário (crate `winresource` ou `embed-resource`, usa o `rc.exe` do Build Tools), assinar o código, enviar para análise da Microsoft a cada versão. |
| **Tamanho do binário** | Hoje cada app tem ~1,7 MB (CRT estática + ~1,3 MB de traduções embutidas) e o Shell 5,2 MB. Em Rust, com `lto`, `codegen-units=1`, `strip` e `panic=abort`, um app D2D fica na faixa de 300–700 KB + as traduções. **Parecido ou menor**; o pacote (~143 MB) é dominado por outras coisas. | Manter o perfil `release` deste teste. |
| **Tempo de compilação** | O crate `windows` é enorme; cada *feature* ligada aumenta o tempo. Primeira compilação do workspace inteiro: alguns minutos; depois, incremental, segundos por app. Hoje o `build.cmd` recompila tudo sempre. | Uma crate `wacos-comum` com as *features* fixas e um workspace só (as dependências compilam uma vez). |
| **Threads + COM** | 130 `std::thread` no C++, muitas passando ponteiros COM. Em Rust, interfaces não ágeis não são `Send`: o compilador recusa. | Passar dados (não objetos COM) entre threads, ou `AgileReference`. É onde o porte mais exige reescrever, não só traduzir. |
| **Estado global** | Centenas de `g_*` acessados de callbacks do Win32. Em Rust, `static mut` é desencorajado (vira erro de referência na edição 2024). | `thread_local!` + `RefCell` para o estado da thread da interface (como no `--janela` do teste). |
| **APIs não documentadas** | `SetWindowCompositionAttribute`, `IPolicyConfig`, `NtQuerySystemInformation`, offsets do Chrome. | Mesmo risco do C++; só muda a sintaxe. |
| **Ferramentas do projeto** | `build.cmd`, `publicar.ps1`, as fotos de teste (`--foto`), o vigia e os scripts `tools\vm-*.ps1` esperam os `.exe` atuais. | Durante a transição, `build.cmd` chamaria `cargo build` para os apps já portados; os nomes dos `.exe` ficam os mesmos. |

## 5. Ordem sugerida de porte

1. **`wacos-comum`** (crate de biblioteca): ajustes.txt, idioma (tabelas geradas), squircle, sombra, símbolos,
   fábricas D2D/DWrite, ícones do Dock, dica. Base para todo o resto. *(1–2 semanas)*
2. **Apps pequenos**: Relógio, Time Machine, Contatos, Calendário, Clima, Lembretes, Música, QuickTime, TextEdit,
   Fotos, Forçar Encerrar, Preview. Validam os padrões (janela, DPI, tema, menu). *(3–5 semanas)*
3. **Apps médios**: Calculadora, Terminal, Captura (Graphics.Capture + gancho de teclado), Monitor de Atividade,
   Setup (instalador: WinHTTP, Agendador de Tarefas). *(3–4 semanas)*
4. **Finder + Ajustes + Notas** (dividem `gfx/shadow/textfield/tahoe`): portar juntos. *(6–8 semanas)*
5. **Shell**, módulo a módulo. Caminho mais seguro: compilar os módulos novos em Rust como `staticlib` com funções
   `extern "C"` e ligar no `WacOSShell.exe` atual, trocando um `.cpp` de cada vez (Dock, barra de menus, Central,
   Ilha...), até sobrar só o `main.cpp`. *(12–16 semanas)*
6. **`WacOSWindow.dll`**: por último, e só se valer a pena. *(3–4 semanas + testes na VM)*
7. **`WacOSGancho.dll`**: **não portar.**

## 6. Estimativa de esforço

| Parte | Linhas C++ | Estimativa (1 pessoa) |
|---|---:|---|
| Comum | ~3 600 | 1–2 semanas |
| Apps pequenos e médios | ~19 000 | 6–9 semanas |
| Finder, Ajustes, Notas | ~22 000 | 6–8 semanas |
| Shell | ~47 000 | 12–16 semanas |
| WacOSWindow.dll | ~4 400 | 3–4 semanas |
| **Total** | **~96 000** | **~28–39 semanas (6–9 meses)** |

Com sessões do Claude fazendo a tradução o texto sai bem mais rápido, mas o gargalo é **testar**: cada peça
precisa ser conferida visualmente (fotos `--foto`, VM) para não perder os detalhes de medida que o WacOS tem hoje.
Durante todo o porte, as builds publicadas continuariam saindo do C++.

## 7. Próximo passo, se for continuar

1. Instalar o Rust (rustup, alvo MSVC) e compilar este teste: `cargo test`, a foto `--foto` e a DLL do `gancho/`
   (conferir com `dumpbin /exports` e o tamanho — a de C++ tem 4,6 KB).
2. Comparar a foto da barra em Rust com a do Shell (`--foto` do C++).
3. Decidir entre o porte completo ou só os apps novos em Rust.
