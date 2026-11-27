//! A versão em Rust é uma instalação à parte, ao lado da do C++ (pedido do usuário, 27/11/2026): pasta, tarefa de
//! login, registro em Aplicativos instalados, atalhos e "Abrir com" próprios, e nunca se atualiza pelo GitHub (as
//! releases de lá são o build do C++ e trocariam esta instalação por ele). Os dados (%APPDATA%\Shell) são os mesmos,
//! para trocar de uma para a outra sem perder os ajustes. Só uma das duas pode ser o shell ativo por vez.

/// %LOCALAPPDATA%\Programs\<PASTA>
pub const PASTA: &str = "WacOS-Rust";
/// nome em Aplicativos instalados, no atalho do Menu Iniciar e na pasta dos apps
pub const NOME: &str = "WacOS (Rust)";
/// tarefa agendada do login (a do C++ é "WacOS")
pub const TAREFA: &str = "WacOS-Rust";
/// tarefa das barras de título sem o Shell (a do C++ é "WacOS Title Bars")
pub const TAREFA_BARRAS: &str = "WacOS-Rust Title Bars";
/// HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\<CHAVE>
pub const CHAVE_DESINSTALAR: &str = "WacOS-Rust";
/// prefixo dos ProgIDs e das Capabilities de Música e QuickTime (os do C++ são SequoiaMusic/SequoiaQuickTime)
pub const PROGID: &str = "WacOSRust";
/// procurar e instalar versões novas pelo GitHub (as releases são do C++: nunca nesta edição)
pub const ATUALIZA_PELO_GITHUB: bool = false;

/// pasta da instalação desta edição
pub fn pasta_instalacao() -> String {
    format!("{}\\Programs\\{PASTA}", std::env::var("LOCALAPPDATA").unwrap_or_default())
}
/// o processo `exe` (caminho completo) é desta instalação? (o instalador só fecha os seus, nunca os do C++)
pub fn desta_instalacao(caminho: &str) -> bool {
    let base = pasta_instalacao().to_lowercase();
    let c = caminho.to_lowercase();
    c.starts_with(&format!("{base}\\")) || !c.contains("\\programs\\wacos\\")
}
