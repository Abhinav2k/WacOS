//! WacOSShell (porte em Rust de src\shell): barra de menus, Dock e painéis no estilo do macOS. Em construção: ver PORTE.md.
#![windows_subsystem = "windows"]
#![allow(dead_code)]

mod abrir;
mod ajudante;
mod alertas;
mod apps;
mod atalhos;
mod bloqueio;
mod atualizacao;
mod dashboard;
mod dialogs;
mod dock;
mod encaixe;
mod espacos;
mod foto;
mod fotojanela;
mod genio;
mod ilha;
mod indice;
mod instalados;
mod janelas;
mod jogo;
mod jogos;
mod launchpad;
mod menubar;
mod menus;
mod mesa;
mod mesas;
mod memoria;
mod migrar;
mod missioncontrol;
mod notarapida;
mod notificacoes;
mod palco;
mod pastas;
mod pendente;
mod pilhas;
mod ponteiro;
mod principal;
mod progresso;
mod tray;
mod anim;
mod backdrop;
mod boot;
mod brilho;
mod cantos;
mod central;
mod composicao;
mod leve;
mod limites;
mod liquid;
mod revelar;
mod seletor;
mod sentinela;
mod shell;
mod sobre;
mod siri;
mod som;
mod sombras;
mod spotlight;
mod tempo;
mod ui;
mod vidro;
mod voz;
mod widgets;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(r) = ajudante::rodar(&args) {
        std::process::exit(r);
    }
    if let Some(q) = args.iter().find_map(|a| a.strip_prefix("--teste-indice=")) {
        indice::teste(q); // só lê o indice.db salvo
        return;
    }
    if let Some(out) = args.iter().find_map(|a| a.strip_prefix("--foto=")) {
        std::process::exit(match foto::rodar(out, &args) {
            Ok(()) => 0,
            Err(e) => {
                let _ = std::fs::write(format!("{out}.erro.txt"), format!("{e:?}"));
                1
            }
        });
    }
    // o Shell de verdade (barras, ganchos, janelas); os módulos que faltam portar estão em pendente.rs (sem efeito)
    std::process::exit(principal::rodar(&args));
}

/// sai do Shell (devolve a barra do Windows)
pub fn quit(motivo: &str) {
    principal::quit(motivo);
}
/// reaplica a área de trabalho (o que a barra e o Dock reservam)
pub fn apply_work_area() {
    principal::apply_work_area();
}
