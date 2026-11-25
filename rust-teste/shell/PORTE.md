# Porte do Shell (src/shell → rust-teste/shell)

Um módulo Rust por arquivo C++ (mesmo nome). Estado de cada um:

| C++ | linhas | Rust | estado |
|---|---:|---|---|
| main.cpp | 1609 | main.rs | pendente |
| anim.cpp | 131 | anim.rs | pendente |
| ui.cpp | 1029 | ui.rs | pendente |
| liquid.cpp | 37 | liquid.rs | pendente |
| (comum) vidro.h, squircle.h, gpu.h, docicone.h | | vidro.rs, squircle.rs, gpu.rs, docicone.rs | pendente |

Regras do teste: nunca rodar o Shell de verdade no PC; só `--foto` (desenha num PNG, sem janelas, sem ganchos,
sem esconder a barra do Windows, sem gravar o ajustes.txt).
