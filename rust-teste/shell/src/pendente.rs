//! Módulos do Shell ainda não portados: só a interface que os portados usam, sem efeito. Cada um sai daqui quando o
//! porte dele entra (ver PORTE.md).
#![allow(dead_code, unused_variables)]

pub mod quicklook {
    #[allow(unused_imports)]
    use comum::windows::Win32::Foundation::*;
    pub fn close() {}

    pub fn toggle(path: &str) {}
}
pub mod tela_cheia {
    #[allow(unused_imports)]
    use comum::windows::Win32::Foundation::*;
    /// app em tela cheia no monitor principal ou Windows em "não incomodar" (main.cpp NaoIncomodar)
    pub fn nao_incomodar() -> bool {
        crate::principal::nao_incomodar(Default::default())
    }
}
pub mod barras {
    #[allow(unused_imports)]
    use comum::windows::Win32::Foundation::*;
    pub fn stop() {}
}
