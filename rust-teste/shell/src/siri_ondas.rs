//! siri_ondas.rs: o efeito visual da Siri. É o porte, para Rust e Direct2D, do "ios-siri-animation" (as ondas
//! volumétricas da Siri do iOS 27: quatro fitas coloridas em forma de fuso que se cruzam e brilham). No original é um
//! fragment shader GLSL (Three.js); aqui a mesma conta roda na CPU, num bitmap pequeno (só a faixa das ondas) que o
//! Direct2D desenha por cima do painel da Siri (siri.rs).
//!
//! Troca o brilho colorido que corria pela borda do painel (siri.rs: `brilho`), que continua no código: com
//! `siri_efeito=classico` no ajustes.txt o brilho antigo volta (padrão: `ondas`). Nada mais do painel muda (tamanho,
//! vidro, ícone, texto, microfone, molas de abrir e fechar).
//!
//! O que veio do shader, com as mesmas contas e os mesmos números:
//! - o fuso: a altura de cada onda vai a zero nas duas pontas (`sin(nx·π)^2.8`) e as pontas somem suavemente (`edgeFade`);
//! - quatro ondas com frequência, amplitude, espessura e fase próprias, e uma respiração lenta na amplitude;
//! - o brilho de cada fita: `pow(espessura / (distância + 0.32·espessura), 1.5)`, somado (luz aditiva);
//! - a entrada em sequência: as ondas aparecem uma depois da outra, saindo de uma amplitude pequena;
//! - o núcleo quente (onde as ondas se cruzam e a densidade passa do limite, a luz vai ao branco);
//! - a paleta "Intelligence" (#002fff, #00ffde, #fa1f1f, #ff930d).
//! O que ficou de fora de propósito: a refração da ilha e a morfose da cápsula (o painel já é de vidro e tem a mola
//! dele, `anim::panel_in`).
//!
//! Tudo até a marca `// ---- Direct2D` é só `std` (a conta pura, que dá para rodar e testar fora do Windows).

use std::f32::consts::PI;

// ---------------------------------------------------------------- os números do shader (PARAMS de js/main.js)
/// paleta "Intelligence", em RGB 0..1
const CORES: [[f32; 3]; 4] = [[0.0, 0.1843, 1.0], [0.0, 1.0, 0.8706], [0.9804, 0.1216, 0.1216], [1.0, 0.5765, 0.0510]];
const AMP_PESO: [f32; 4] = [1.30, 0.70, 1.22, 0.72];
const ESP_PESO: [f32; 4] = [1.35, 0.72, 1.30, 0.75];
const FASE_PESO: [f32; 4] = [0.00, 0.38, 0.75, 1.15];
const X_SCALE: f32 = 1.6;
/// largura do fuso em relação à "largura atual" (spindleWidth)
const LARG_FUSO: f32 = 2.3;
/// pinTaper: quão afunilado é o fuso
const AFUNILA: f32 = 2.8;
/// edgeFade: as pontas somem nesta fração de cada lado
const BORDA_SUAVE: f32 = 0.42;
const BRILHO: f32 = 1.15;
const NUCLEO_LIMITE: f32 = 7.2;
const NUCLEO_FORCA: f32 = 3.2;
/// phaseDistance e speed
const DIST_FASE: f32 = -4.1;
const VELOCIDADE: f32 = -2.7;
/// introStartAmp: a amplitude de onde cada onda começa a crescer
const AMP_INICIAL: f32 = 0.20;
/// as ondas aparecem em FADE_S e depois crescem em INTRO_S (no demo 0,50 s e 0,65 s; aqui o primeiro é mais curto,
/// porque o painel já está aberto quando a Siri começa a pensar)
const FADE_S: f32 = 0.35;
const INTRO_S: f32 = 0.65;

// ---------------------------------------------------------------- as medidas no painel (DIP)
/// amplitude de uma onda de peso 1 e espessura da fita no meio do fuso (no demo: 0.110 e 0.056 da largura da ilha, que
/// aqui ficariam grandes demais para os 20 DIP de folga embaixo do painel)
const AMP_DIP: f32 = 6.5;
const ESP_DIP: f32 = 1.9;
/// meia altura da faixa desenhada (acima e abaixo do eixo das ondas)
pub const MEIA_ALTURA: f32 = 26.0;
/// quanto o eixo das ondas fica acima da borda de baixo do painel
const BAIXO: f32 = 8.0;

#[inline]
fn ss(e0: f32, e1: f32, x: f32) -> f32 {
    // smoothstep do GLSL (também com e0 > e1, como o shader usa nas pontas)
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
#[inline]
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// uma coluna da faixa: o que cada onda vale naquele x (só depende de x e do tempo, não do y)
#[derive(Clone, Copy, Default)]
struct Coluna {
    viva: bool,
    /// deslocamento vertical do eixo de cada onda
    cy: [f32; 4],
    /// espessura da fita
    esp: [f32; 4],
    /// a máscara das pontas
    mascara: f32,
}

/// Pinta a faixa das ondas em `buf` (BGRA com alfa premultiplicado, `w`×`h` pixels, linhas seguidas).
/// A faixa tem `largura` DIP de largura e 2·`meia_alt` de altura, com o eixo das ondas no meio.
/// `ts`: segundos desde que as ondas começaram; `forca`: 0..1 (a luz de tudo, para apagar no fim);
/// `escuro`: no painel claro, onde as ondas se cruzam a cor se mantém em vez de ir ao branco.
pub fn pinta(buf: &mut [u8], w: usize, h: usize, largura: f32, meia_alt: f32, ts: f32, forca: f32, escuro: bool) {
    debug_assert!(buf.len() >= w * h * 4);
    buf[..w * h * 4].fill(0);
    if w == 0 || h == 0 || forca <= 0.0 {
        return;
    }
    let lw = largura / LARG_FUSO; // a "largura atual" do shader
    let aparece = ss(0.0, 1.0, ts / FADE_S); // u_waveFade
    let intro = ((ts - FADE_S) / INTRO_S).clamp(0.0, 1.0); // u_waveIntro
    let tt = VELOCIDADE * ts; // u_time
    let luz = BRILHO * aparece * forca;
    if luz <= 0.0 {
        return;
    }
    // quanto cada onda já entrou (a entrada é escalonada: uma depois da outra)
    let mut prog = [0f32; 4];
    for (i, p) in prog.iter_mut().enumerate() {
        let ini = i as f32 / 3.0 * 0.42;
        let raw = ((intro - ini) / 0.58).clamp(0.0, 1.0);
        *p = raw * raw * (3.0 - 2.0 * raw);
    }
    // por coluna
    let mut cols = vec![Coluna::default(); w];
    for (px, c) in cols.iter_mut().enumerate() {
        let x = ((px as f32 + 0.5) / w as f32 - 0.5) * largura;
        let nx = x / largura + 0.5;
        if nx <= 0.0 || nx >= 1.0 {
            continue;
        }
        let env = (nx * PI).sin().max(0.0).powf(AFUNILA);
        c.mascara = ss(0.0, BORDA_SUAVE, nx) * ss(1.0, 1.0 - BORDA_SUAVE, nx);
        if env < 1e-4 || c.mascara < 1e-4 {
            continue;
        }
        let ang = x / lw * X_SCALE; // baseAngle
        for i in 0..4 {
            let resp = 1.0 + 0.12 * (tt * 1.5 + i as f32 * 1.3).sin(); // dynamicHarmonic
            let amp = lerp(AMP_INICIAL, AMP_PESO[i] * resp, prog[i]) * AMP_DIP * env;
            let fase = DIST_FASE * FASE_PESO[i] * prog[i];
            c.cy[i] = (ang + tt + fase).sin() * amp;
            c.esp[i] = ESP_DIP * env * lerp(1.0, ESP_PESO[i], prog[i]);
        }
        c.viva = true;
    }
    // por pixel
    for py in 0..h {
        let y = ((py as f32 + 0.5) / h as f32 - 0.5) * 2.0 * meia_alt;
        // as pontas de cima e de baixo da faixa apagam, para o brilho não terminar numa linha reta
        let janela = 1.0 - ss(0.55 * meia_alt, meia_alt, y.abs());
        if janela <= 0.0 {
            continue;
        }
        let linha = &mut buf[py * w * 4..(py + 1) * w * 4];
        for (px, c) in cols.iter().enumerate() {
            if !c.viva {
                continue;
            }
            let (mut r, mut g, mut b) = (0f32, 0f32, 0f32);
            let (mut dens, mut cruza) = (0f32, 0f32);
            for i in 0..4 {
                let esp = c.esp[i];
                if esp < 1e-3 {
                    continue;
                }
                let dist = (y + c.cy[i]).abs();
                let v = (esp / (dist + esp * 0.32)).min(1.0);
                let wv = v * v.sqrt() * c.mascara; // pow(v, 1.5): glowFalloff
                r += wv * CORES[i][0];
                g += wv * CORES[i][1];
                b += wv * CORES[i][2];
                dens += wv;
                cruza += ss(esp * 2.2, 0.0, dist);
            }
            if dens > NUCLEO_LIMITE && cruza >= 2.6 {
                // o núcleo quente: onde as ondas se cruzam com densidade alta, a luz vai ao branco
                let f = ss(NUCLEO_LIMITE, NUCLEO_LIMITE + 3.0, dens) * 0.85;
                r = lerp(r, NUCLEO_FORCA, f);
                g = lerp(g, NUCLEO_FORCA, f);
                b = lerp(b, NUCLEO_FORCA, f);
            }
            let k = luz * janela;
            let (mut r, mut g, mut b) = (r * k, g * k, b * k);
            let m = r.max(g).max(b);
            if m <= 0.002 {
                continue;
            }
            if !escuro && m > 1.0 {
                // painel claro: a cor se mantém onde a luz passa de 1 (no escuro ela vai ao branco, como no shader)
                r /= m;
                g /= m;
                b /= m;
            }
            let (r, g, b) = (r.min(1.0), g.min(1.0), b.min(1.0));
            let a = r.max(g).max(b); // alfa = a luz mais forte: sobre o escuro soma, sobre o claro cobre
            let o = &mut linha[px * 4..px * 4 + 4];
            o[0] = (b * 255.0 + 0.5) as u8;
            o[1] = (g * 255.0 + 0.5) as u8;
            o[2] = (r * 255.0 + 0.5) as u8;
            o[3] = (a * 255.0 + 0.5) as u8;
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    const W: usize = 420;
    const H: usize = 78;
    fn quadro(ts: f32, forca: f32, escuro: bool) -> Vec<u8> {
        let mut b = vec![0xAAu8; W * H * 4]; // sujo de propósito: pinta() tem que limpar
        pinta(&mut b, W, H, 280.0, MEIA_ALTURA, ts, forca, escuro);
        b
    }
    fn soma_alfa(b: &[u8]) -> u64 {
        b.chunks(4).map(|p| p[3] as u64).sum()
    }

    #[test]
    fn sem_forca_nao_desenha_nada() {
        assert_eq!(soma_alfa(&quadro(2.0, 0.0, true)), 0);
    }
    #[test]
    fn no_instante_zero_nao_aparece_nada() {
        assert_eq!(soma_alfa(&quadro(0.0, 1.0, true)), 0);
    }
    #[test]
    fn depois_de_um_tempo_aparece() {
        assert!(soma_alfa(&quadro(2.0, 1.0, true)) > 20_000);
    }
    #[test]
    fn forca_menor_apaga_a_luz() {
        let (cheia, fraca) = (soma_alfa(&quadro(2.0, 1.0, true)), soma_alfa(&quadro(2.0, 0.3, true)));
        assert!(fraca < cheia / 2, "{fraca} vs {cheia}");
    }
    #[test]
    fn as_pontas_do_fuso_ficam_vazias() {
        let b = quadro(2.0, 1.0, true);
        for py in 0..H {
            for px in [0usize, 1, W - 2, W - 1] {
                assert_eq!(b[(py * W + px) * 4 + 3], 0, "ponta ({px},{py})");
            }
        }
    }
    #[test]
    fn as_bordas_de_cima_e_de_baixo_da_faixa_ficam_vazias() {
        let b = quadro(2.0, 1.0, true);
        for py in [0usize, H - 1] {
            assert!((0..W).all(|px| b[(py * W + px) * 4 + 3] <= 2), "linha {py}");
        }
    }
    #[test]
    fn premultiplicado_valido_e_sem_nan() {
        for escuro in [true, false] {
            for ts in [0.2f32, 0.6, 1.0, 2.5, 7.0] {
                for p in quadro(ts, 1.0, escuro).chunks(4) {
                    assert!(p[0] <= p[3] && p[1] <= p[3] && p[2] <= p[3], "cor acima do alfa: {p:?}");
                }
            }
        }
    }
    #[test]
    fn no_painel_claro_a_cor_se_mantem_e_no_escuro_vai_ao_branco() {
        // o meio do fuso com as ondas todas cruzadas e abertas: no escuro há pixels brancos, no claro não
        let brancos = |b: &[u8]| b.chunks(4).filter(|p| p[3] == 255 && p[0] > 240 && p[1] > 240 && p[2] > 240).count();
        let (esc, cla) = (quadro(0.5, 1.0, true), quadro(0.5, 1.0, false));
        assert!(brancos(&esc) > 0);
        assert!(brancos(&cla) < brancos(&esc));
    }
    #[test]
    fn muda_com_o_tempo_e_o_buffer_maior_que_a_faixa_nao_estoura() {
        assert_ne!(quadro(2.0, 1.0, true), quadro(2.3, 1.0, true));
        let mut grande = vec![7u8; W * H * 4 + 64];
        pinta(&mut grande, W, H, 280.0, MEIA_ALTURA, 2.0, 1.0, true);
        assert!(grande[W * H * 4..].iter().all(|&v| v == 7)); // não mexe no que sobra
    }
}

// ---- Direct2D: o que liga a conta ao painel
use std::cell::{Cell, RefCell};

use comum::windows::Win32::Graphics::Direct2D::Common::*;
use comum::windows::Win32::Graphics::Direct2D::*;
use comum::windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use comum::*;

use crate::shell;

/// o efeito novo está ligado? (siri_efeito=classico volta ao brilho da borda; lido uma vez por troca de ajustes)
pub fn ativo() -> bool {
    thread_local! {
        static C: Cell<(u64, bool)> = const { Cell::new((u64::MAX, true)) };
    }
    let g = shell::geracao();
    C.with(|c| {
        let (cg, v) = c.get();
        if cg == g {
            return v;
        }
        let v = shell::setting("siri_efeito", "ondas") != "classico";
        c.set((g, v));
        v
    })
}

thread_local! {
    static PIXELS: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

/// Desenha as ondas na borda de baixo do painel `bx` (DIP, no sistema de coordenadas atual de `dc`).
/// `t_ms`: tempo desde que as ondas começaram; `forca`: 0..1; `escala`: DIP -> pixels da tela (a resolução do bitmap).
pub unsafe fn desenha(dc: &ID2D1DeviceContext, bx: RectF, t_ms: f64, forca: f32, escala: f32, escuro: bool) {
    if forca <= 0.004 {
        return;
    }
    let larg_painel = bx.right - bx.left;
    // o fuso ocupa o meio do painel (metade da largura, entre 200 e 300 DIP), sem passar das bordas
    let largura = (larg_painel * 0.5).clamp(200.0, 300.0).min((larg_painel - 40.0).max(60.0));
    let (cx, yc) = ((bx.left + bx.right) / 2.0, bx.bottom - BAIXO);
    let dens = escala.clamp(1.0, 1.5); // a luz é macia: mais que 1,5 px por DIP não aparece
    let (w, h) = ((largura * dens).ceil() as usize, (2.0 * MEIA_ALTURA * dens).ceil() as usize);
    let props = D2D1_BITMAP_PROPERTIES1 {
        pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
        dpiX: 96.0,
        dpiY: 96.0,
        bitmapOptions: D2D1_BITMAP_OPTIONS_NONE,
        colorContext: std::mem::ManuallyDrop::new(None),
    };
    PIXELS.with(|p| {
        let mut p = p.borrow_mut();
        if p.len() < w * h * 4 {
            p.resize(w * h * 4, 0);
        }
        pinta(&mut p, w, h, largura, MEIA_ALTURA, (t_ms / 1000.0) as f32, forca, escuro);
        if let Ok(bmp) = dc.CreateBitmap(D2D_SIZE_U { width: w as u32, height: h as u32 }, Some(p.as_ptr() as *const _), (w * 4) as u32, &props) {
            let dest = rf(cx - largura / 2.0, yc - MEIA_ALTURA, cx + largura / 2.0, yc + MEIA_ALTURA);
            dc.DrawBitmap(&bmp, Some(&dest), 1.0, D2D1_INTERPOLATION_MODE_LINEAR, None, None);
        }
    });
}
