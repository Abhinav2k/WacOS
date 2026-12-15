//! siri_ondas.rs: o efeito visual da Siri. É o porte, para Rust e Direct2D, do "ios-siri-animation" (as ondas
//! volumétricas da Siri do iOS 27: quatro fitas coloridas em forma de fuso que se cruzam e brilham). No original é um
//! fragment shader GLSL (Three.js); aqui a mesma conta roda na CPU, num bitmap pequeno (só a faixa do corpo de vidro) que o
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
//! - o corpo de vidro: uma pílula que a mola do demo (rigidez 450, amortecimento 28) infla até um squircle
//!   (`|x|^2.4 + |y|^2.4 = 1`), escuro em cima e translúcido embaixo, com o fio de luz de baixo (menisco). Ele nasce
//!   na borda de baixo do painel, metade dentro e metade fora, como uma gota que se solta do painel.
//! O que ficou de fora de propósito: a refração do fundo (a luz que o vidro entorta; no Direct2D não há como ler o que
//! está atrás da janela) e a pílula da Dynamic Island do alto da tela.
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
/// o "cục": o corpo de vidro que nasce na borda de baixo do painel, uma pílula que a mola infla até a forma de squircle
/// (superelipse |x|^2.4 + |y|^2.4 = 1, como no demo). Meia largura e meia altura da pílula (p = 0) e do corpo cheio (p = 1)
const HW_MIN: f32 = 40.0;
const HW_MAX: f32 = 112.0;
const HH_MIN: f32 = 10.0;
const HH_MAX: f32 = 22.0;
/// o expoente do squircle (o demo: 2.4)
const N_SQ: f32 = 2.4;
/// a mola de abrir do demo: rigidez 450, amortecimento 28, massa 1
const MOLA_K: f32 = 450.0;
const MOLA_C: f32 = 28.0;
/// amplitude de uma onda de peso 1 e espessura da fita no meio do fuso (no demo 0.110 e 0.056 da meia largura da ilha;
/// aqui o corpo é bem mais baixo que o da ilha, então os números são os da proporção da altura)
const AMP_DIP: f32 = 4.0;
const ESP_DIP: f32 = 1.5;
/// a faixa que o bitmap cobre: 280 x 60 DIP, com o corpo no centro
pub const REGIAO_LARG: f32 = 280.0;
pub const MEIA_ALTURA: f32 = 30.0;
/// o centro do corpo fica este tanto abaixo da borda de baixo do painel (metade dentro, metade fora, na folga do painel)
const CENTRO_ABAIXO: f32 = 3.0;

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
    /// (|x|/meia largura)^N e o gradiente em x de r, para o contorno do squircle
    pxn: f32,
    ax: f32,
    /// deslocamento vertical do eixo de cada onda
    cy: [f32; 4],
    /// espessura da fita
    esp: [f32; 4],
    /// a máscara das pontas
    mascara: f32,
}

/// Pinta o corpo de vidro com as ondas dentro em `buf` (BGRA com alfa premultiplicado, `w`×`h` pixels, linhas seguidas).
/// A faixa tem `larg_reg` x `alt_reg` DIP, com o centro do corpo no meio.
/// `p`: quanto o corpo já nasceu (0 = pílula, 1 = cheio; passa de 1 na mola); `ts`: segundos desde que as ondas
/// começaram; `forca`: 0..1 (a luz de tudo, para apagar no fim); `escuro`: o painel é escuro (muda só o fio da borda).
#[allow(clippy::too_many_arguments)]
pub fn pinta(buf: &mut [u8], w: usize, h: usize, larg_reg: f32, alt_reg: f32, p: f32, ts: f32, forca: f32, escuro: bool) {
    debug_assert!(buf.len() >= w * h * 4);
    buf[..w * h * 4].fill(0);
    if w == 0 || h == 0 || forca <= 0.0 {
        return;
    }
    let p = p.clamp(-0.05, 1.25);
    let (hw, hh) = (lerp(HW_MIN, HW_MAX, p).max(2.0), lerp(HH_MIN, HH_MAX, p).max(1.5));
    let visivel = (forca * 1.5).min(1.0);
    let pxd = larg_reg / w as f32; // um pixel em DIP
    // as ondas: o fuso tem 2,3 meias larguras; só aparecem quando o corpo já está quase cheio
    let largura_fuso = LARG_FUSO * hw;
    let aparece = ss(0.0, 1.0, ts / FADE_S) * ss(0.55, 0.95, p); // u_waveFade
    let intro = ((ts - FADE_S) / INTRO_S).clamp(0.0, 1.0); // u_waveIntro
    let tt = VELOCIDADE * ts; // u_time
    let luz = BRILHO * aparece * forca;
    let mut prog = [0f32; 4];
    for (i, pr) in prog.iter_mut().enumerate() {
        let ini = i as f32 / 3.0 * 0.42;
        let raw = ((intro - ini) / 0.58).clamp(0.0, 1.0);
        *pr = raw * raw * (3.0 - 2.0 * raw);
    }
    let mut cols = vec![Coluna::default(); w];
    for (px, c) in cols.iter_mut().enumerate() {
        let x = ((px as f32 + 0.5) / w as f32 - 0.5) * larg_reg;
        let rx = x.abs() / hw;
        c.pxn = rx.powf(N_SQ);
        c.ax = rx.powf(N_SQ - 1.0) / hw;
        if luz <= 0.0 {
            continue;
        }
        let nx = x / largura_fuso + 0.5;
        if nx <= 0.0 || nx >= 1.0 {
            continue;
        }
        let env = (nx * PI).sin().max(0.0).powf(AFUNILA);
        c.mascara = ss(0.0, BORDA_SUAVE, nx) * ss(1.0, 1.0 - BORDA_SUAVE, nx);
        if env < 1e-4 || c.mascara < 1e-4 {
            continue;
        }
        let ang = x / hw * X_SCALE; // baseAngle: wp.x = x / "largura atual"
        for i in 0..4 {
            let resp = 1.0 + 0.12 * (tt * 1.5 + i as f32 * 1.3).sin(); // dynamicHarmonic
            let amp = lerp(AMP_INICIAL, AMP_PESO[i] * resp, prog[i]) * AMP_DIP * env;
            let fase = DIST_FASE * FASE_PESO[i] * prog[i];
            c.cy[i] = (ang + tt + fase).sin() * amp;
            c.esp[i] = ESP_DIP * env * lerp(1.0, ESP_PESO[i], prog[i]);
        }
        c.viva = true;
    }
    for py in 0..h {
        let y = ((py as f32 + 0.5) / h as f32 - 0.5) * alt_reg;
        let ry = y.abs() / hh;
        let (pyn, ay) = (ry.powf(N_SQ), ry.powf(N_SQ - 1.0) / hh);
        let linha = &mut buf[py * w * 4..(py + 1) * w * 4];
        for (px, c) in cols.iter().enumerate() {
            let s = c.pxn + pyn;
            if s > 1.4 {
                continue; // fora do corpo
            }
            // a distância assinada ao contorno (DIP, negativa dentro): (r - 1) / |grad r|, com r = s^(1/N)
            let (cob, db) = if s < 0.45 {
                (1.0, 99.0)
            } else {
                let r = s.powf(1.0 / N_SQ);
                let g = r.powf(1.0 - N_SQ) * (c.ax * c.ax + ay * ay).sqrt();
                let d = (r - 1.0) / g.max(1e-4);
                (ss(pxd * 0.75, -pxd * 0.75, d), (-d).max(0.0))
            };
            if cob <= 0.0 {
                continue;
            }
            let yr = y / hh; // -1 em cima, 1 embaixo
            // o corpo: preto (como a ilha do demo), um pouco mais transparente embaixo, onde o demo deixa o fundo passar
            let ab = lerp(0.94, 0.62, ss(-0.3, 0.9, yr));
            let (mut r, mut g, mut b, mut a) = (0.03 * ab, 0.03 * ab, 0.045 * ab, ab);
            // as ondas por cima do corpo (luz aditiva, alfa = a luz mais forte)
            if c.viva && luz > 0.0 {
                let (mut wr, mut wg, mut wb) = (0f32, 0f32, 0f32);
                let (mut dens, mut cruza) = (0f32, 0f32);
                for i in 0..4 {
                    let esp = c.esp[i];
                    if esp < 1e-3 {
                        continue;
                    }
                    let dist = (y + c.cy[i]).abs();
                    let v = (esp / (dist + esp * 0.32)).min(1.0);
                    let wv = v * v.sqrt() * c.mascara; // pow(v, 1.5): glowFalloff
                    wr += wv * CORES[i][0];
                    wg += wv * CORES[i][1];
                    wb += wv * CORES[i][2];
                    dens += wv;
                    cruza += ss(esp * 2.2, 0.0, dist);
                }
                if dens > NUCLEO_LIMITE && cruza >= 2.6 {
                    let f = ss(NUCLEO_LIMITE, NUCLEO_LIMITE + 3.0, dens) * 0.85;
                    wr = lerp(wr, NUCLEO_FORCA, f);
                    wg = lerp(wg, NUCLEO_FORCA, f);
                    wb = lerp(wb, NUCLEO_FORCA, f);
                }
                let (wr, wg, wb) = ((wr * luz).min(1.0), (wg * luz).min(1.0), (wb * luz).min(1.0));
                let aw = wr.max(wg).max(wb);
                r = wr + r * (1.0 - aw);
                g = wg + g * (1.0 - aw);
                b = wb + b * (1.0 - aw);
                a = aw + a * (1.0 - aw);
            }
            // o brilho do vidro: o fio de baixo (menisco, o do demo), um reflexo fraco em cima e o contorno
            let bf = ((y + hh * 0.25) / (hh * 1.25)).clamp(0.0, 1.0);
            let sobre = |r: &mut f32, g: &mut f32, b: &mut f32, a: &mut f32, cor: [f32; 3], k: f32| {
                *r = *r * (1.0 - k) + cor[0] * k;
                *g = *g * (1.0 - k) + cor[1] * k;
                *b = *b * (1.0 - k) + cor[2] * k;
                *a = *a * (1.0 - k) + k;
            };
            sobre(&mut r, &mut g, &mut b, &mut a, [0.96, 0.98, 1.0], ss(1.4, 0.0, db) * bf * 0.97);
            sobre(&mut r, &mut g, &mut b, &mut a, [1.0, 1.0, 1.0], ss(1.8, 0.0, db) * (1.0 - bf) * 0.22);
            let fio = if escuro { [1.0, 1.0, 1.0] } else { [0.0, 0.0, 0.0] };
            sobre(&mut r, &mut g, &mut b, &mut a, fio, ss(1.0, 0.0, db) * if escuro { 0.16 } else { 0.14 });
            let k = cob * visivel;
            let o = &mut linha[px * 4..px * 4 + 4];
            o[0] = ((b * k).min(1.0) * 255.0 + 0.5) as u8;
            o[1] = ((g * k).min(1.0) * 255.0 + 0.5) as u8;
            o[2] = ((r * k).min(1.0) * 255.0 + 0.5) as u8;
            o[3] = ((a * k).min(1.0) * 255.0 + 0.5) as u8;
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    const W: usize = 420;
    const H: usize = 90;
    fn quadro(p: f32, ts: f32, forca: f32, escuro: bool) -> Vec<u8> {
        let mut b = vec![0xAAu8; W * H * 4]; // sujo de propósito: pinta() tem que limpar
        pinta(&mut b, W, H, REGIAO_LARG, 2.0 * MEIA_ALTURA, p, ts, forca, escuro);
        b
    }
    fn soma_alfa(b: &[u8]) -> u64 {
        b.chunks(4).map(|p| p[3] as u64).sum()
    }
    /// pixels bem coloridos (as ondas): saturação alta e brilho alto
    fn coloridos(b: &[u8]) -> usize {
        b.chunks(4).filter(|p| p[3] > 200 && (p[0].max(p[1]).max(p[2]) as i32 - p[0].min(p[1]).min(p[2]) as i32) > 150).count()
    }

    #[test]
    fn sem_forca_nao_desenha_nada() {
        assert_eq!(soma_alfa(&quadro(1.0, 2.0, 0.0, true)), 0);
    }
    #[test]
    fn a_pilula_e_menor_que_o_corpo_cheio() {
        let (pilula, cheio) = (soma_alfa(&quadro(0.0, 2.0, 1.0, true)), soma_alfa(&quadro(1.0, 2.0, 1.0, true)));
        assert!(pilula > 0 && pilula * 3 < cheio, "{pilula} vs {cheio}");
    }
    #[test]
    fn as_ondas_so_aparecem_com_o_corpo_aberto_e_com_o_tempo() {
        assert_eq!(coloridos(&quadro(1.0, 0.0, 1.0, true)), 0);
        assert_eq!(coloridos(&quadro(0.0, 3.0, 1.0, true)), 0);
        assert!(coloridos(&quadro(1.0, 3.0, 1.0, true)) > 100);
    }
    #[test]
    fn forca_menor_apaga_tudo() {
        let (cheia, fraca) = (soma_alfa(&quadro(1.0, 2.0, 1.0, true)), soma_alfa(&quadro(1.0, 2.0, 0.2, true)));
        assert!(fraca < cheia, "{fraca} vs {cheia}");
    }
    #[test]
    fn mesmo_estourando_na_mola_o_corpo_cabe_na_faixa() {
        let b = quadro(1.25, 2.0, 1.0, true);
        for py in 0..H {
            for px in [0usize, 1, W - 2, W - 1] {
                assert_eq!(b[(py * W + px) * 4 + 3], 0, "lado ({px},{py})");
            }
        }
        for py in [0usize, H - 1] {
            assert!((0..W).all(|px| b[(py * W + px) * 4 + 3] == 0), "linha {py}");
        }
    }
    #[test]
    fn premultiplicado_valido() {
        for escuro in [true, false] {
            for (p, ts) in [(0.0f32, 0.1f32), (0.5, 0.6), (1.0, 1.0), (1.2, 2.5), (-0.05, 7.0)] {
                for px in quadro(p, ts, 1.0, escuro).chunks(4) {
                    assert!(px[0] <= px[3] && px[1] <= px[3] && px[2] <= px[3], "cor acima do alfa: {px:?}");
                }
            }
        }
    }
    #[test]
    fn muda_com_o_tempo_e_o_buffer_maior_que_a_faixa_nao_estoura() {
        assert_ne!(quadro(1.0, 2.0, 1.0, true), quadro(1.0, 2.3, 1.0, true));
        let mut grande = vec![7u8; W * H * 4 + 64];
        pinta(&mut grande, W, H, REGIAO_LARG, 2.0 * MEIA_ALTURA, 1.0, 2.0, 1.0, true);
        assert!(grande[W * H * 4..].iter().all(|&v| v == 7)); // não mexe no que sobra
    }
    #[test]
    fn o_corpo_e_simetrico_para_os_lados() {
        let b = quadro(1.0, 0.0, 1.0, true); // sem ondas: só o corpo
        for py in 0..H {
            for px in 0..W / 2 {
                let (e, d) = (b[(py * W + px) * 4 + 3] as i32, b[(py * W + (W - 1 - px)) * 4 + 3] as i32);
                assert!((e - d).abs() <= 1, "({px},{py}) {e} vs {d}");
            }
        }
    }
}

// ---- Direct2D: o que liga a conta ao painel
use std::cell::{Cell, RefCell};

use comum::windows::Win32::Graphics::Direct2D::Common::*;
use comum::windows::Win32::Graphics::Direct2D::*;
use comum::windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use comum::*;

use crate::{anim, shell};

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

/// a mola que infla o corpo (o SpringPhysics do demo: 4 subpassos por quadro, no máximo 33 ms)
#[derive(Clone, Copy, Default)]
struct Mola {
    p: f32,
    v: f32,
    ultimo: f64,
}
thread_local! {
    static M: Cell<Mola> = const { Cell::new(Mola { p: 0.0, v: 0.0, ultimo: 0.0 }) };
}
fn mola_estado() -> Mola {
    M.with(|m| m.get())
}
fn mola_passo(alvo: f32, agora: f64) -> f32 {
    M.with(|m| {
        let mut e = m.get();
        if agora - e.ultimo > 400.0 {
            e = Mola { p: 0.0, v: 0.0, ultimo: agora }; // um efeito novo começa do zero (pílula)
        }
        let dt = (((agora - e.ultimo) / 1000.0) as f32).clamp(0.0, 0.033);
        let sub = dt / 4.0;
        for _ in 0..4 {
            let a = -MOLA_K * (e.p - alvo) - MOLA_C * e.v;
            e.v += a * sub;
            e.p += e.v * sub;
        }
        if e.v.abs() < 1e-4 && (e.p - alvo).abs() < 1e-4 {
            e.p = alvo;
            e.v = 0.0;
        }
        e.ultimo = agora;
        m.set(e);
        e.p
    })
}

thread_local! {
    static PIXELS: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

/// Desenha o corpo de vidro na borda de baixo do painel `bx` (DIP, no sistema de coordenadas atual de `dc`). Ele está sempre
/// lá, como a pílula; `aberto` (a Siri pensando, ouvindo ou com uma pergunta sendo digitada) faz a mola inflá-lo até o
/// corpo cheio, com as ondas dentro, e fechado ela o encolhe de volta.
/// `t_ms`: tempo desde que abriu (a entrada das ondas); `escala`: DIP -> pixels da tela (a resolução do bitmap).
pub unsafe fn desenha(dc: &ID2D1DeviceContext, bx: RectF, t_ms: f64, aberto: bool, escala: f32, escuro: bool) {
    let p = mola_passo(if aberto { 1.0 } else { 0.0 }, anim::now());
    desenha_com(dc, bx, t_ms, 1.0, escala, escuro, p);
}

/// Precisa de quadros? A mola ainda está andando, ou o corpo está aberto (as ondas correm).
pub fn mexendo(aberto: bool) -> bool {
    let e = mola_estado();
    aberto || e.v != 0.0 || e.p != 0.0
}

/// O mesmo que `desenha` com o corpo já aberto e parado (sem a mola): para a foto da Siri, que desenha um quadro só.
pub unsafe fn desenha_aberto(dc: &ID2D1DeviceContext, bx: RectF, t_ms: f64, escala: f32, escuro: bool) {
    desenha_com(dc, bx, t_ms, 1.0, escala, escuro, 1.0);
}

unsafe fn desenha_com(dc: &ID2D1DeviceContext, bx: RectF, t_ms: f64, forca: f32, escala: f32, escuro: bool, p: f32) {
    let (cx, yc) = ((bx.left + bx.right) / 2.0, bx.bottom + CENTRO_ABAIXO);
    let dens = escala.clamp(1.0, 1.5); // o vidro é macio: mais que 1,5 px por DIP não aparece
    let (w, h) = ((REGIAO_LARG * dens).ceil() as usize, (2.0 * MEIA_ALTURA * dens).ceil() as usize);
    let props = D2D1_BITMAP_PROPERTIES1 {
        pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
        dpiX: 96.0,
        dpiY: 96.0,
        bitmapOptions: D2D1_BITMAP_OPTIONS_NONE,
        colorContext: std::mem::ManuallyDrop::new(None),
    };
    PIXELS.with(|px| {
        let mut px = px.borrow_mut();
        if px.len() < w * h * 4 {
            px.resize(w * h * 4, 0);
        }
        pinta(&mut px, w, h, REGIAO_LARG, 2.0 * MEIA_ALTURA, p, (t_ms / 1000.0) as f32, forca, escuro);
        if let Ok(bmp) = dc.CreateBitmap(D2D_SIZE_U { width: w as u32, height: h as u32 }, Some(px.as_ptr() as *const _), (w * 4) as u32, &props) {
            let dest = rf(cx - REGIAO_LARG / 2.0, yc - MEIA_ALTURA, cx + REGIAO_LARG / 2.0, yc + MEIA_ALTURA);
            dc.DrawBitmap(&bmp, Some(&dest), 1.0, D2D1_INTERPOLATION_MODE_LINEAR, None, None);
        }
    });
}
