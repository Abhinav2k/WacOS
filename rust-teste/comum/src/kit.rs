//! Kit de componentes do WacOS: os controles que os apps desenhavam cada um do seu jeito (botão, interruptor,
//! caixa de seleção, barra de progresso, segmentos). Desenham no alvo do `app2d` e seguem o tema atual
//! (`tema::vidro()`: Tahoe e Golden Gate = vidro; Sequoia = chapado). O app só diz onde, o quê e em que estado;
//! guardar a área clicável continua com o app (cada um já tem a sua lista de `hits`).
//!
//! Para o app que já tem as suas cores (Forçar Encerrar, Relógio), `Papel::Cores` e `Botao::borda` mantêm o visual
//! que ele tinha; quem não tem usa `Papel::Normal`/`Principal`/`Perigo` e herda o tema.
use windows::Win32::Graphics::DirectWrite::*;

use crate::app2d::{self, br, dark, fill, fmt_wa, rt, stroke_rect, text};
use crate::*;

/// o azul de destaque do sistema
pub fn destaque() -> Cor {
    rgb(0, 122, 255, 1.0)
}
/// o vermelho de ação destrutiva
pub fn perigo() -> Cor {
    rgb(255, 59, 48, 1.0)
}

#[derive(Clone, Copy)]
pub enum Papel {
    /// a ação principal: cor de destaque, texto branco
    Principal,
    /// a ação comum: vidro no Tahoe, cinza chapado nos outros temas
    Normal,
    /// ação destrutiva: vermelho, texto branco
    Perigo,
    /// o app manda o fundo e o texto
    Cores { fundo: Cor, texto: Cor },
}

#[derive(Clone, Copy)]
pub struct Botao<'a> {
    pub r: RectF,
    pub texto: &'a str,
    pub papel: Papel,
    pub ativo: bool,
    /// o ponteiro está em cima
    pub hover: bool,
    /// contorno fino (só para `Papel::Cores` e `Normal` chapado)
    pub borda: Option<Cor>,
    /// raio dos cantos; None = cápsula no vidro e 6 nos outros temas
    pub raio: Option<f32>,
    pub tamanho: f32,
}

impl<'a> Botao<'a> {
    pub fn novo(r: RectF, texto: &'a str, papel: Papel) -> Self {
        Botao { r, texto, papel, ativo: true, hover: false, borda: None, raio: None, tamanho: 13.0 }
    }
    pub fn ativo(mut self, v: bool) -> Self {
        self.ativo = v;
        self
    }
    pub fn hover(mut self, v: bool) -> Self {
        self.hover = v;
        self
    }
    pub fn borda(mut self, c: Cor) -> Self {
        self.borda = Some(c);
        self
    }
    pub fn raio(mut self, v: f32) -> Self {
        self.raio = Some(v);
        self
    }
    pub fn tamanho(mut self, v: f32) -> Self {
        self.tamanho = v;
        self
    }
    pub fn desenhar(self) {
        botao(self)
    }
}

fn clarear(c: Cor, d: f32) -> Cor {
    col((c.r + d).min(1.0), (c.g + d).min(1.0), (c.b + d).min(1.0), c.a)
}

/// desenha um botão (o texto centralizado, o fundo conforme o papel e o estado)
pub fn botao(b: Botao) {
    let escuro = dark();
    let vidro = crate::tema::vidro();
    let r = b.r;
    let rad = b.raio.unwrap_or(if vidro || (r.bottom - r.top) < 14.0 { (r.bottom - r.top) / 2.0 } else { 6.0 });
    let mut cor_texto = if escuro { rgb(255, 255, 255, 1.0) } else { rgb(0, 0, 0, 0.85) };
    let preenchido = |c: Cor| {
        let c = if b.hover { clarear(c, 0.06) } else { c };
        fill(r, c, rad);
    };
    match b.papel {
        Papel::Principal | Papel::Perigo if b.ativo => {
            let base = if matches!(b.papel, Papel::Perigo) { perigo() } else { destaque() };
            preenchido(base);
            if vidro {
                // um brilho fino no alto, como o botão de destaque do Tahoe
                stroke_rect(rf(r.left + 0.5, r.top + 0.5, r.right - 0.5, r.bottom - 0.5), col(1.0, 1.0, 1.0, 0.28), (rad - 0.5).max(0.0), 0.7);
            }
            cor_texto = rgb(255, 255, 255, 1.0);
        }
        Papel::Cores { fundo, texto } => {
            preenchido(fundo);
            cor_texto = texto;
        }
        _ => {
            // Normal, ou principal/perigo desligado
            if vidro && b.borda.is_none() {
                app2d::glass_button_radius(r, escuro, b.hover && b.ativo, rad);
            } else {
                let base = if escuro { col(1.0, 1.0, 1.0, 0.14) } else { col(0.0, 0.0, 0.0, 0.07) };
                fill(r, if b.hover && b.ativo { Cor { a: (base.a + 0.05).min(1.0), ..base } } else { base }, rad);
            }
        }
    }
    if let Some(c) = b.borda {
        stroke_rect(rf(r.left + 0.5, r.top + 0.5, r.right - 0.5, r.bottom - 0.5), c, rad, 1.0);
    }
    if !b.ativo {
        cor_texto = Cor { a: cor_texto.a * 0.4, ..cor_texto };
    }
    let f = fmt_wa(b.tamanho, DWRITE_FONT_WEIGHT_MEDIUM, DWRITE_TEXT_ALIGNMENT_CENTER);
    text(b.texto, &f, r, cor_texto);
}

/// o interruptor (38 x 22): trilho verde ligado, cinza desligado, bolinha branca
pub fn interruptor(r: RectF, ligado: bool, ativo: bool) {
    let escuro = dark();
    let rad = (r.bottom - r.top) / 2.0;
    let a = if ativo { 1.0 } else { 0.4 };
    let trilho = if ligado {
        rgb(52, 199, 89, a)
    } else if escuro {
        col(1.0, 1.0, 1.0, 0.16 * a)
    } else {
        col(0.0, 0.0, 0.0, 0.12 * a)
    };
    fill(r, trilho, rad);
    let d = (r.bottom - r.top) - 4.0;
    let x = if ligado { r.right - 2.0 - d } else { r.left + 2.0 };
    unsafe {
        br().SetColor(&col(0.0, 0.0, 0.0, 0.18 * a));
        rt().FillEllipse(&ell(pt(x + d / 2.0, r.top + 2.0 + d / 2.0 + 0.8), d / 2.0, d / 2.0), br());
        br().SetColor(&col(1.0, 1.0, 1.0, a));
        rt().FillEllipse(&ell(pt(x + d / 2.0, r.top + 2.0 + d / 2.0), d / 2.0, d / 2.0), br());
    }
}

/// a caixa de seleção (16 x 16) com o centro em `c`
pub fn caixa(c: Ponto, ligada: bool, ativa: bool) {
    let escuro = dark();
    let a = if ativa { 1.0 } else { 0.4 };
    let r = rf(c.x - 8.0, c.y - 8.0, c.x + 8.0, c.y + 8.0);
    if ligada {
        fill(r, Cor { a, ..destaque() }, 4.0);
        app2d::polyline(&[pt(c.x - 4.0, c.y), pt(c.x - 1.0, c.y + 3.0), pt(c.x + 4.5, c.y - 3.5)], col(1.0, 1.0, 1.0, a), 1.8, false);
    } else {
        fill(r, if escuro { col(1.0, 1.0, 1.0, 0.10 * a) } else { col(1.0, 1.0, 1.0, a) }, 4.0);
        stroke_rect(inflate(r, -0.5), if escuro { col(1.0, 1.0, 1.0, 0.30 * a) } else { col(0.0, 0.0, 0.0, 0.25 * a) }, 4.0, 1.0);
    }
}

/// a barra de progresso (altura qualquer; 4 a 6 é o normal), `frac` de 0 a 1
pub fn progresso(r: RectF, frac: f32) {
    let escuro = dark();
    let rad = (r.bottom - r.top) / 2.0;
    fill(r, if escuro { col(1.0, 1.0, 1.0, 0.16) } else { col(0.0, 0.0, 0.0, 0.10) }, rad);
    let f = frac.clamp(0.0, 1.0);
    if f > 0.0 {
        let w = ((r.right - r.left) * f).max(r.bottom - r.top);
        fill(rf(r.left, r.top, r.left + w, r.bottom), destaque(), rad);
    }
}

/// os segmentos: uma tira com um rótulo por parte, o selecionado destacado. Devolve a área de cada segmento
/// para o app guardar nos cliques.
pub fn segmentos(r: RectF, rotulos: &[&str], sel: usize) -> Vec<RectF> {
    let escuro = dark();
    let rad = (r.bottom - r.top) / 2.0;
    let radius = if crate::tema::vidro() { rad } else { 6.0 };
    fill(r, if escuro { col(1.0, 1.0, 1.0, 0.10) } else { col(0.0, 0.0, 0.0, 0.06) }, radius);
    let n = rotulos.len().max(1) as f32;
    let w = (r.right - r.left - 4.0) / n;
    let mut v = Vec::with_capacity(rotulos.len());
    for (i, t) in rotulos.iter().enumerate() {
        let s = rf(r.left + 2.0 + w * i as f32, r.top + 2.0, r.left + 2.0 + w * (i as f32 + 1.0), r.bottom - 2.0);
        if i == sel {
            fill(s, if escuro { col(1.0, 1.0, 1.0, 0.20) } else { col(1.0, 1.0, 1.0, 1.0) }, (radius - 2.0).max(4.0));
        }
        let f = fmt_wa(12.0, DWRITE_FONT_WEIGHT_MEDIUM, DWRITE_TEXT_ALIGNMENT_CENTER);
        text(t, &f, s, if escuro { rgb(255, 255, 255, 1.0) } else { rgb(0, 0, 0, 0.85) });
        v.push(s);
    }
    v
}

/// o campo de busca (lupa + texto ou o aviso em cinza). `foco` desenha o anel de destaque. O texto digitado
/// continua com o app (ou com `app2d::field_open`).
pub fn campo_busca(r: RectF, texto: &str, aviso: &str, foco: bool) {
    let escuro = dark();
    app2d::glass_field(r, escuro);
    let rad = if crate::tema::vidro() { (r.bottom - r.top) / 2.0 } else { 6.0 };
    if foco {
        stroke_rect(inflate(r, -0.5), Cor { a: 0.8, ..destaque() }, rad, 2.0);
    }
    let cy = (r.top + r.bottom) / 2.0;
    app2d::icon_search(pt(r.left + 14.0, cy), if escuro { col(1.0, 1.0, 1.0, 0.55) } else { col(0.0, 0.0, 0.0, 0.5) }, 1.0);
    let f = fmt_wa(13.0, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_LEADING);
    let (t, c) = if texto.is_empty() {
        (aviso, if escuro { col(1.0, 1.0, 1.0, 0.45) } else { col(0.0, 0.0, 0.0, 0.40) })
    } else {
        (texto, if escuro { rgb(255, 255, 255, 0.9) } else { rgb(0, 0, 0, 0.85) })
    };
    text(t, &f, rf(r.left + 28.0, r.top, r.right - 10.0, r.bottom), c);
}

/// o cartão: um painel de cantos redondos (vidro claro no Tahoe, chapado nos outros temas)
pub fn cartao(r: RectF, raio: f32) {
    let escuro = dark();
    if crate::tema::vidro() {
        app2d::glass_field(r, escuro);
        fill(r, if escuro { col(1.0, 1.0, 1.0, 0.04) } else { col(1.0, 1.0, 1.0, 0.5) }, raio);
    } else {
        fill(r, if escuro { col(1.0, 1.0, 1.0, 0.06) } else { col(1.0, 1.0, 1.0, 0.8) }, raio);
    }
    stroke_rect(inflate(r, -0.5), if escuro { col(1.0, 1.0, 1.0, 0.08) } else { col(0.0, 0.0, 0.0, 0.08) }, raio, 1.0);
}
