//! 由来の窓を描く — 未確定文字列の下に出す GDI の小窓（明朝体）。
//!
//! **何を見せるか・いつ開け閉めするか・どこに置くかは [`crate::yurai_mado`] が決める**
//! （OS を知らないので Linux で試験してある）。ここは Windows の作法だけ——窓を作り、
//! 明朝の字体を選び、ふりがなを字の上に載せて描く。字体は DLL の隣に置いた一點明體
//! （康熙字典以來の活字の字形）をプロセスに私的に読み込んで先に試し、無ければ游明朝へ落ちる。
//!
//! ## なぜ自前の小窓か
//!
//! 矢立の Windows 殻は**候補窓を持たない**（候補は未確定文字列の中で送る）。TSF の
//! `ITfCandidateListUIElement` を立てるのは候補窓そのものの仕事で、由来を見せるためだけに
//! 起こすには重い。ふりがなを字の上に載せる組版は標準の吹き出し（tooltip）では出来ない。
//! そこで**焦点を奪はない**（`WS_EX_NOACTIVATE`）最前面の小窓を一つ、スレッドごとに持つ。
//! 焦点を奪へば composition がアプリ側から打ち切られ、見てゐた候補ごと消える。
//!
//! 窓は押せば隠れる。隠れたことは TIP が次の打鍵の前に [`is_visible`] で知り、
//! 開閉の状態を合はせる（窓の手続きからは TIP の状態に触らない）。
//!
//! ## 窓の手続きと状態
//!
//! TIP は STA で動き、窓も同じスレッドに作るので、状態は `thread_local` に置く。
//! 窓の手続きは `WM_PAINT` でだけ状態を**借り**（`try_borrow`——借りられなければ描かない）、
//! ほかの通知では触らない。`extern "system"` の中で panic すれば他人のアプリごと落ちるからである。

use std::cell::RefCell;
use std::ffi::c_void;
use std::sync::Once;

use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::SIZE;
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    AddFontResourceExW, BeginPaint, CreateFontW, CreateSolidBrush, DeleteObject, DrawTextW,
    EndPaint, FillRect, GetDC, GetDeviceCaps, GetMonitorInfoW, GetTextExtentPoint32W, GetTextFaceW,
    InvalidateRect, MonitorFromRect, ReleaseDC, SelectObject, SetBkMode, SetTextColor, TextOutW,
    CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DT_CALCRECT, DT_EDITCONTROL,
    DT_NOPREFIX, DT_WORDBREAK, FF_ROMAN, FR_PRIVATE, FW_NORMAL, FW_SEMIBOLD, HDC, HFONT,
    LOGPIXELSY, MONITORINFO, MONITOR_DEFAULTTONEAREST, OUT_DEFAULT_PRECIS, PAINTSTRUCT,
    TRANSPARENT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect, GetCursorPos, IsWindowVisible,
    LoadCursorW, RegisterClassExW, SetWindowPos, SetWindowTextW, ShowWindow, UnregisterClassW,
    CS_DROPSHADOW, HWND_TOPMOST, IDC_ARROW, MA_NOACTIVATE, SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_HIDE,
    WM_ERASEBKGND, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_PAINT, WM_RBUTTONUP, WNDCLASSEXW,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

use crate::yurai_mado::{self, Panel, MEI_PT, MINCHO, MOJI_PT, NAIYOU_PT, RUBI_PT, TEBIKI_PT};

const CLASS: PCWSTR = w!("YatateYuraiMado");

// 色（COLORREF は 0x00BBGGRR）。生成りの紙に墨。
const KAMI: COLORREF = rgb(250, 247, 240);
const SUMI: COLORREF = rgb(28, 28, 28);
const USUZUMI: COLORREF = rgb(110, 104, 96);
const FUCHI: COLORREF = rgb(165, 152, 132);

const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    COLORREF((r as u32) | ((g as u32) << 8) | ((b as u32) << 16))
}

/// 窓の幅の上限（ポイント）。出典の中身はこの幅で折り返す。
const MAX_W_PT: i32 = 300;

/// 明朝の字体一揃へ。DPI が変はれば作り直す。
struct Fonts {
    dpi: i32,
    moji: HFONT,
    rubi: HFONT,
    mei: HFONT,
    naiyou: HFONT,
    tebiki: HFONT,
}

impl Drop for Fonts {
    fn drop(&mut self) {
        for f in [self.moji, self.rubi, self.mei, self.naiyou, self.tebiki] {
            // SAFETY: 自分で作つた字体。DC から外した後にしか落ちない。
            unsafe {
                let _ = DeleteObject(f.into());
            }
        }
    }
}

#[derive(Default)]
struct State {
    hwnd: Option<HWND>,
    panel: Option<Panel>,
    fonts: Option<Fonts>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

fn pt_to_px(pt: i32, dpi: i32) -> i32 {
    (pt * dpi + 36) / 72
}

fn font(face: &str, pt: i32, dpi: i32, bold: bool) -> HFONT {
    let weight = if bold { FW_SEMIBOLD } else { FW_NORMAL };
    // SAFETY: 値だけを渡す。字体名は呼出の間生きてゐる。
    unsafe {
        CreateFontW(
            -pt_to_px(pt, dpi),
            0,
            0,
            0,
            weight.0 as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            CLEARTYPE_QUALITY,
            FF_ROMAN.0 as u32,
            &HSTRING::from(face),
        )
    }
}

/// 一點明體（DLL の隣の書體）を**このプロセスにだけ**読み込む（`FR_PRIVATE`）。一度だけ。
///
/// 窓を初めて出す時に呼ぶ（DLL を読んだ時ではない——TIP は文字を受け取る全アプリへ
/// 読み込まれるので、由来を見ないプロセスにまで 26MB の書體を開かせない）。
/// 書體が無い・読めなければ何もしない。[`choose_face`] が名を確かめて游明朝へ落とす。
/// 外すのはプロセスの終はりに GDI が自ら行ふ。
fn load_kouki() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let Ok(dll) = crate::registration::module_path(crate::dll::module_handle()) else {
            return;
        };
        let path = yurai_mado::kouki_path(&dll);
        if !std::path::Path::new(&path).is_file() {
            return;
        }
        // SAFETY: 道は呼出の間生きてゐる。FR_PRIVATE はこのプロセスだけに効く。
        unsafe {
            AddFontResourceExW(&HSTRING::from(path), FR_PRIVATE, None);
        }
    });
}

/// 一點明體が在ればそれを、無ければ游明朝、それも無ければ ＭＳ 明朝を。GDI は無い字体名にも黙つて代はりを返すので、
/// 選ばれた名を読み返して確かめる。
fn choose_face(hdc: HDC, dpi: i32) -> &'static str {
    for face in MINCHO {
        let f = font(face, MOJI_PT, dpi, false);
        let mut buf = [0u16; 64];
        // SAFETY: hdc は生きてゐる DC。選んだ字体は読み返した後に戻して消す。
        let got = unsafe {
            let old = SelectObject(hdc, f.into());
            let n = GetTextFaceW(hdc, Some(&mut buf));
            SelectObject(hdc, old);
            let _ = DeleteObject(f.into());
            String::from_utf16_lossy(&buf[..n.max(1) as usize - 1])
        };
        if yurai_mado::is_same_face(face, &got) {
            return face;
        }
    }
    MINCHO[MINCHO.len() - 1]
}

fn fonts_for(hdc: HDC, dpi: i32) -> Fonts {
    load_kouki();
    let face = choose_face(hdc, dpi);
    Fonts {
        dpi,
        moji: font(face, MOJI_PT, dpi, false),
        rubi: font(face, RUBI_PT, dpi, false),
        mei: font(face, MEI_PT, dpi, true),
        naiyou: font(face, NAIYOU_PT, dpi, false),
        tebiki: font(face, TEBIKI_PT, dpi, false),
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn text_width(hdc: HDC, f: HFONT, s: &str) -> (i32, i32) {
    let w = wide(if s.is_empty() { "　" } else { s });
    let mut size = SIZE::default();
    // SAFETY: hdc は生きてゐる DC、w は呼出の間生きてゐる。
    unsafe {
        let old = SelectObject(hdc, f.into());
        let _ = GetTextExtentPoint32W(hdc, &w, &mut size);
        SelectObject(hdc, old);
    }
    (if s.is_empty() { 0 } else { size.cx }, size.cy)
}

/// 折り返して書く（`draw` が偽なら量るだけ）。返り値は（使つた幅, 高さ）。
fn paragraph(hdc: HDC, f: HFONT, s: &str, x: i32, y: i32, width: i32, draw: bool) -> (i32, i32) {
    let mut buf = wide(s);
    let mut rc = RECT {
        left: x,
        top: y,
        right: x + width,
        bottom: y,
    };
    let flags = DT_WORDBREAK | DT_EDITCONTROL | DT_NOPREFIX;
    // SAFETY: hdc は生きてゐる DC、buf は呼出の間生きてゐる。
    unsafe {
        let old = SelectObject(hdc, f.into());
        DrawTextW(hdc, &mut buf, &mut rc, flags | DT_CALCRECT);
        if draw {
            let mut out = rc;
            out.right = x + width;
            DrawTextW(hdc, &mut buf, &mut out, flags);
        }
        SelectObject(hdc, old);
    }
    (rc.right - rc.left, rc.bottom - rc.top)
}

/// 窓の中身を組む。`inner` は字を置く幅。`draw` が偽なら量るだけ。返り値は窓の大きさ。
fn render(hdc: HDC, fonts: &Fonts, panel: &Panel, inner: i32, draw: bool) -> (i32, i32) {
    let px = |pt| pt_to_px(pt, fonts.dpi);
    let pad = px(8);
    let gap = px(5);
    // SAFETY: hdc は生きてゐる DC。
    unsafe {
        SetBkMode(hdc, TRANSPARENT);
    }
    // ── ふりがな：字の上に読みを載せる ──
    let (_, rubi_h) = text_width(hdc, fonts.rubi, "");
    let (_, moji_h) = text_width(hdc, fonts.moji, "");
    let mut x = pad;
    let y = pad;
    for (moji, yomi) in &panel.ruby {
        let (wm, _) = text_width(hdc, fonts.moji, moji);
        let (wr, _) = text_width(hdc, fonts.rubi, yomi);
        let cell = wm.max(wr);
        if draw {
            // SAFETY: 同上。字の列は呼出の間生きてゐる。
            unsafe {
                SetTextColor(hdc, USUZUMI);
                let old = SelectObject(hdc, fonts.rubi.into());
                let _ = TextOutW(hdc, x + (cell - wr) / 2, y, &wide(yomi));
                SetTextColor(hdc, SUMI);
                SelectObject(hdc, fonts.moji.into());
                let _ = TextOutW(hdc, x + (cell - wm) / 2, y + rubi_h, &wide(moji));
                SelectObject(hdc, old);
            }
        }
        x += cell + px(1);
    }
    let mut used = x - pad;
    let mut y = y + rubi_h + moji_h + gap;
    // 罫一本
    if draw {
        let rule = RECT {
            left: pad,
            top: y - gap / 2,
            right: pad + inner,
            bottom: y - gap / 2 + 1,
        };
        // SAFETY: 作つた筆はすぐ消す。
        unsafe {
            let br = CreateSolidBrush(FUCHI);
            FillRect(hdc, &rule, br);
            let _ = DeleteObject(br.into());
        }
    }
    // ── 出典：名（太字）と中身 ──
    for (mei, naiyou) in &panel.lines {
        if !mei.is_empty() {
            // SAFETY: 同上。
            unsafe { SetTextColor(hdc, SUMI) };
            let (w, h) = paragraph(hdc, fonts.mei, mei, pad, y, inner, draw);
            used = used.max(w);
            y += h;
        }
        // SAFETY: 同上。
        unsafe { SetTextColor(hdc, if mei.is_empty() { USUZUMI } else { SUMI }) };
        let (w, h) = paragraph(hdc, fonts.naiyou, naiyou, pad, y, inner, draw);
        used = used.max(w);
        y += h + gap / 2;
    }
    // ── 手引き ──
    y += gap / 2;
    // SAFETY: 同上。
    unsafe { SetTextColor(hdc, USUZUMI) };
    let (w, h) = paragraph(hdc, fonts.tebiki, panel.tebiki, pad, y, inner, draw);
    used = used.max(w);
    y += h + pad;
    (used + 2 * pad, y)
}

/// 窓の大きさを量る。最大の幅で一度組み、実際に要つた幅で組み直して高さを得る。
fn measure(hdc: HDC, fonts: &Fonts, panel: &Panel) -> (i32, i32) {
    let pad = pt_to_px(8, fonts.dpi);
    let max_inner = pt_to_px(MAX_W_PT, fonts.dpi) - 2 * pad;
    let (w, _) = render(hdc, fonts, panel, max_inner, false);
    let inner = (w - 2 * pad).clamp(pt_to_px(120, fonts.dpi), max_inner);
    let (_, h) = render(hdc, fonts, panel, inner, false);
    (inner + 2 * pad, h)
}

fn module() -> HINSTANCE {
    HINSTANCE(crate::dll::module_handle() as *mut c_void)
}

/// 窓を（無ければ）作る。
fn ensure_window(state: &mut State) -> Option<HWND> {
    if let Some(h) = state.hwnd {
        return Some(h);
    }
    let hinst = module();
    // SAFETY: 窓の類は DLL の実体に結ぶ。既に在れば（同じプロセスの別スレッドの TIP が
    // 登録した）、それをそのまま使ふ——手続きは同じ DLL の同じ関数である。
    unsafe {
        let class = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_DROPSHADOW,
            lpfnWndProc: Some(wndproc),
            hInstance: hinst,
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: CLASS,
            ..Default::default()
        };
        RegisterClassExW(&class);
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
            CLASS,
            w!(""),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(hinst),
            None,
        )
        .ok()?;
        state.hwnd = Some(hwnd);
        Some(hwnd)
    }
}

/// 窓を出す。`anchor` は未確定文字列（注目文節）の画面上の長方形。取れなければ鼠の位置に出す。
pub fn show(panel: Panel, anchor: Option<RECT>) {
    let placed = STATE.with(|cell| {
        let Ok(mut st) = cell.try_borrow_mut() else {
            return None;
        };
        let hwnd = ensure_window(&mut st)?;
        // SAFETY: 自分の窓の DC。必ず返す。
        let size = unsafe {
            let hdc = GetDC(Some(hwnd));
            let dpi = GetDeviceCaps(Some(hdc), LOGPIXELSY).max(96);
            if st.fonts.as_ref().map(|f| f.dpi) != Some(dpi) {
                st.fonts = Some(fonts_for(hdc, dpi));
            }
            let size = st.fonts.as_ref().map(|f| measure(hdc, f, &panel));
            ReleaseDC(Some(hwnd), hdc);
            size?
        };
        let anchor = anchor.unwrap_or_else(|| {
            let mut p = POINT::default();
            // SAFETY: 出力先は手元の値。
            let _ = unsafe { GetCursorPos(&mut p) };
            RECT {
                left: p.x,
                top: p.y,
                right: p.x,
                bottom: p.y + 16,
            }
        });
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        // SAFETY: 出力先は手元の値。
        let work = unsafe {
            let mon = MonitorFromRect(&anchor, MONITOR_DEFAULTTONEAREST);
            if GetMonitorInfoW(mon, &mut mi).as_bool() {
                mi.rcWork
            } else {
                RECT {
                    left: i32::MIN / 2,
                    top: i32::MIN / 2,
                    right: i32::MAX / 2,
                    bottom: i32::MAX / 2,
                }
            }
        };
        let (x, y) = yurai_mado::place(
            (anchor.left, anchor.top, anchor.right, anchor.bottom),
            size,
            (work.left, work.top, work.right, work.bottom),
            4,
        );
        let title = HSTRING::from(panel.plain_text());
        st.panel = Some(panel);
        Some((hwnd, x, y, size, title))
    });
    // 窓へ通知を送る呼出は、状態を借りてゐない所で行ふ（手続きが借りに来ても衝突しない）
    let Some((hwnd, x, y, (w, h), title)) = placed else {
        return;
    };
    // SAFETY: 自分の窓。
    unsafe {
        // 題に中身を入れておく（読み上げが拾ふ）
        let _ = SetWindowTextW(hwnd, &title);
        let _ = SetWindowPos(
            hwnd,
            Some(HWND_TOPMOST),
            x,
            y,
            w,
            h,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
        let _ = InvalidateRect(Some(hwnd), None, true);
    }
}

/// 窓を隠す。
pub fn hide() {
    let hwnd = STATE.with(|cell| {
        let mut st = cell.try_borrow_mut().ok()?;
        st.panel = None;
        st.hwnd
    });
    if let Some(hwnd) = hwnd {
        // SAFETY: 自分の窓。
        unsafe {
            let _ = ShowWindow(hwnd, SW_HIDE);
        }
    }
}

/// 窓が見えてゐるか（押されて隠れたかを TIP が知るため）。
pub fn is_visible() -> bool {
    STATE.with(|cell| {
        cell.try_borrow()
            .ok()
            .and_then(|st| st.hwnd)
            // SAFETY: 問合せのみ。
            .is_some_and(|h| unsafe { IsWindowVisible(h).as_bool() })
    })
}

/// 窓を壊す（`Deactivate`）。DLL が外される前に窓の類も外しておく——外し損ねて DLL が
/// 読み直されると、古い手続きの番地を指した類が残る。別スレッドの窓が在れば外れないが、それで良い。
pub fn destroy() {
    let hwnd = STATE.with(|cell| {
        let mut st = cell.try_borrow_mut().ok()?;
        st.panel = None;
        st.fonts = None;
        st.hwnd.take()
    });
    // SAFETY: 自分の窓と自分の類。
    unsafe {
        if let Some(hwnd) = hwnd {
            let _ = DestroyWindow(hwnd);
        }
        let _ = UnregisterClassW(CLASS, Some(module()));
    }
}

fn paint(hwnd: HWND) {
    let mut ps = PAINTSTRUCT::default();
    // SAFETY: WM_PAINT の中。BeginPaint と EndPaint を必ず対にする。
    unsafe {
        let hdc = BeginPaint(hwnd, &mut ps);
        let mut rc = RECT::default();
        let _ = GetClientRect(hwnd, &mut rc);
        let bg = CreateSolidBrush(KAMI);
        FillRect(hdc, &rc, bg);
        let _ = DeleteObject(bg.into());
        let edge = CreateSolidBrush(FUCHI);
        windows::Win32::Graphics::Gdi::FrameRect(hdc, &rc, edge);
        let _ = DeleteObject(edge.into());
        STATE.with(|cell| {
            if let Ok(st) = cell.try_borrow() {
                if let (Some(fonts), Some(panel)) = (st.fonts.as_ref(), st.panel.as_ref()) {
                    let pad = pt_to_px(8, fonts.dpi);
                    render(hdc, fonts, panel, rc.right - rc.left - 2 * pad, true);
                }
            }
        });
        let _ = EndPaint(hwnd, &ps);
    }
}

extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            paint(hwnd);
            LRESULT(0)
        }
        // 背景は WM_PAINT で塗る（ちらつかせない）
        WM_ERASEBKGND => LRESULT(1),
        // 押されても焦点を奪はない（奪へば composition が打ち切られる）
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        // 押せば閉ぢる。TIP は次の打鍵の前に is_visible() で知る
        WM_LBUTTONUP | WM_RBUTTONUP => {
            // SAFETY: 自分の窓。
            unsafe {
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
            LRESULT(0)
        }
        // SAFETY: 既定の処理へ渡す。
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}
