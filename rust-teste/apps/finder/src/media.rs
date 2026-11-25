//! media.cpp: áudio e vídeo do Quick Look, pelo Media Foundation Media Engine (o motor do app Filmes e TV) no modo
//! "frame server". Diferença do C++: lá cada quadro vai para uma textura da GPU compartilhada com o Direct2D do Finder;
//! aqui (HwndRenderTarget, sem o dispositivo D3D11 do gfx.cpp) o quadro vai para um bitmap WIC e é copiado para o
//! ID2D1Bitmap.
#![allow(dead_code, non_snake_case)]

use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering};

use comum::windows::core::*;
use comum::windows::Win32::Foundation::*;
use comum::windows::Win32::Graphics::Direct2D::Common::*;
use comum::windows::Win32::Graphics::Direct2D::*;
use comum::windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use comum::windows::Win32::Graphics::Imaging::*;
use comum::windows::Win32::Media::MediaFoundation::*;
use comum::windows::Win32::System::Com::*;
use comum::windows::Win32::UI::WindowsAndMessaging::PostMessageW;
use comum::Global;

static NOTIFY_HWND: AtomicIsize = AtomicIsize::new(0);
static NOTIFY_MSG: AtomicU32 = AtomicU32::new(0);

#[implement(IMFMediaEngineNotify)]
struct Notify;
impl IMFMediaEngineNotify_Impl for Notify_Impl {
    /// chega numa thread do Media Foundation: só repassa para a janela
    fn EventNotify(&self, ev: u32, _p1: usize, _p2: u32) -> Result<()> {
        let h = NOTIFY_HWND.load(Ordering::Relaxed);
        if h != 0 {
            unsafe {
                let _ = PostMessageW(HWND(h as *mut _), NOTIFY_MSG.load(Ordering::Relaxed), WPARAM(ev as usize), LPARAM(0));
            }
        }
        Ok(())
    }
}
#[derive(Default)]
struct St {
    started: bool,
    factory: Option<IMFMediaEngineClassFactory>,
    eng: Option<IMFMediaEngine>,
    wic: Option<IWICBitmap>,
    bmp: Option<ID2D1Bitmap>,
    bmp_rt: isize,
    vw: u32,
    vh: u32,
    cur: String,
    ready: bool,
    ended: bool,
    failed: bool,
}
static ST: Global<Option<St>> = Global::new(None);
fn st() -> &'static mut St {
    ST.get().get_or_insert_with(St::default)
}
fn start() -> bool {
    let s = st();
    if s.started {
        return s.factory.is_some();
    }
    s.started = true;
    unsafe {
        if MFStartup(MF_VERSION, MFSTARTUP_LITE).is_err() {
            return false;
        }
        s.factory = CoCreateInstance(&CLSID_MFMediaEngineClassFactory, None, CLSCTX_INPROC_SERVER).ok();
    }
    s.factory.is_some()
}
/// eventos chegam como msg(wParam = evento)
pub fn init(h: HWND, msg: u32) {
    NOTIFY_HWND.store(h.0 as isize, Ordering::Relaxed);
    NOTIFY_MSG.store(msg, Ordering::Relaxed);
}
pub fn open(path: &str) -> bool {
    close();
    if !start() {
        return false;
    }
    let s = st();
    unsafe {
        let r = (|| -> Result<IMFMediaEngine> {
            let mut attr: Option<IMFAttributes> = None;
            MFCreateAttributes(&mut attr, 3)?;
            let attr = attr.unwrap();
            let n: IMFMediaEngineNotify = Notify.into();
            attr.SetUnknown(&MF_MEDIA_ENGINE_CALLBACK, &n)?;
            attr.SetUINT32(&MF_MEDIA_ENGINE_VIDEO_OUTPUT_FORMAT, DXGI_FORMAT_B8G8R8A8_UNORM.0 as u32)?;
            s.factory.as_ref().unwrap().CreateInstance(0, &attr)
        })();
        let Ok(eng) = r else { return false };
        s.cur = path.into();
        s.ready = false;
        s.ended = false;
        s.failed = false;
        s.vw = 0;
        s.vh = 0;
        let _ = eng.SetAutoPlay(true); // o Quick Look do Mac já começa tocando
        let src = BSTR::from(path);
        if eng.SetSource(&src).is_err() {
            s.failed = true;
        }
        s.eng = Some(eng);
    }
    !s.failed
}
pub fn close() {
    let s = st();
    if let Some(e) = s.eng.take() {
        unsafe {
            let _ = e.Shutdown();
        }
    }
    s.wic = None;
    s.bmp = None;
    s.cur.clear();
    s.vw = 0;
    s.vh = 0;
    s.ready = false;
    s.ended = false;
    s.failed = false;
}
pub fn on_event(ev: u32) {
    let s = st();
    let Some(e) = s.eng.clone() else { return };
    unsafe {
        match MF_MEDIA_ENGINE_EVENT(ev as i32) {
            MF_MEDIA_ENGINE_EVENT_LOADEDMETADATA => {
                if e.HasVideo().as_bool() {
                    let _ = e.GetNativeVideoSize(Some(&mut s.vw), Some(&mut s.vh));
                }
                s.ready = true;
            }
            MF_MEDIA_ENGINE_EVENT_ENDED => s.ended = true,
            MF_MEDIA_ENGINE_EVENT_PLAYING => s.ended = false,
            MF_MEDIA_ENGINE_EVENT_ERROR => s.failed = true,
            _ => {}
        }
    }
}
pub fn path() -> String {
    st().cur.clone()
}
pub fn active() -> bool {
    st().eng.is_some()
}
pub fn ready() -> bool {
    st().ready
}
pub fn failed() -> bool {
    st().failed
}
pub fn has_video() -> bool {
    st().vw > 0 && st().vh > 0
}
pub fn video_w() -> u32 {
    st().vw
}
pub fn video_h() -> u32 {
    st().vh
}
pub fn paused() -> bool {
    match &st().eng {
        Some(e) => (unsafe { e.IsPaused().as_bool() }) || st().ended,
        None => true,
    }
}
pub fn ended() -> bool {
    st().ended
}
pub fn duration() -> f64 {
    let d = st().eng.as_ref().map(|e| unsafe { e.GetDuration() }).unwrap_or(0.0);
    if d.is_finite() {
        d
    } else {
        0.0
    }
}
pub fn time() -> f64 {
    st().eng.as_ref().map(|e| unsafe { e.GetCurrentTime() }).unwrap_or(0.0)
}
pub fn seek(t: f64) {
    if let Some(e) = &st().eng {
        unsafe {
            let _ = e.SetCurrentTime(t.max(0.0));
        }
        st().ended = false;
    }
}
pub fn muted() -> bool {
    st().eng.as_ref().map(|e| unsafe { e.GetMuted().as_bool() }).unwrap_or(false)
}
pub fn set_muted(m: bool) {
    if let Some(e) = &st().eng {
        unsafe {
            let _ = e.SetMuted(m);
        }
    }
}
pub fn toggle_play() {
    let Some(e) = st().eng.clone() else { return };
    unsafe {
        if st().ended {
            let _ = e.SetCurrentTime(0.0);
            st().ended = false;
            let _ = e.Play();
        } else if e.IsPaused().as_bool() {
            let _ = e.Play();
        } else {
            let _ = e.Pause();
        }
    }
}
/// Copia o quadro novo (se houver) para o bitmap. true se chegou quadro novo.
pub fn update_frame(rt: &ID2D1RenderTarget) -> bool {
    let s = st();
    let Some(e) = s.eng.clone() else { return false };
    if !has_video() {
        return false;
    }
    unsafe {
        match e.OnVideoStreamTick() {
            Ok(pts) if pts >= 0 => {}
            _ => return false,
        }
        if s.wic.is_none() {
            let Ok(f) = CoCreateInstance::<_, IWICImagingFactory>(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) else { return false };
            s.wic = f.CreateBitmap(s.vw, s.vh, &GUID_WICPixelFormat32bppBGRA, WICBitmapCacheOnLoad).ok();
        }
        let Some(wic) = s.wic.clone() else { return false };
        let dst = RECT { left: 0, top: 0, right: s.vw as i32, bottom: s.vh as i32 };
        let black = MFARGB { rgbBlue: 0, rgbGreen: 0, rgbRed: 0, rgbAlpha: 255 };
        if e.TransferVideoFrame(&wic, None, &dst, Some(&black)).is_err() {
            return false;
        }
        let id = rt.as_raw() as isize;
        if s.bmp.is_none() || s.bmp_rt != id {
            let bp = D2D1_BITMAP_PROPERTIES { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_IGNORE }, dpiX: 0.0, dpiY: 0.0 };
            s.bmp = rt.CreateBitmap(D2D_SIZE_U { width: s.vw, height: s.vh }, None, 0, &bp).ok();
            s.bmp_rt = id;
        }
        let Some(b) = &s.bmp else { return false };
        let r = WICRect { X: 0, Y: 0, Width: s.vw as i32, Height: s.vh as i32 };
        if let Ok(lk) = wic.Lock(&r, WICBitmapLockRead.0 as u32) {
            let (mut sz, mut p) = (0u32, std::ptr::null_mut());
            let stride = lk.GetStride().unwrap_or(s.vw * 4);
            if lk.GetDataPointer(&mut sz, &mut p).is_ok() {
                let _ = b.CopyFromMemory(None, p as *const _, stride);
            }
        }
        true
    }
}
pub fn frame() -> Option<ID2D1Bitmap> {
    st().bmp.clone()
}
