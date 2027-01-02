use super::*;
use windows_sys::Win32::UI::Controls::{DRAWITEMSTRUCT, ODS_FOCUS, ODS_SELECTED};

const DECLINE: i32 = 101;
const AGREE: i32 = 102;
const NOTE: i32 = 103;
const WIDTH: i32 = 608;
const HEIGHT: i32 = 526;

thread_local! {
    static DARK: Cell<bool> = const { Cell::new(false) };
    static SCALE: Cell<f32> = const { Cell::new(1.) };
    static AGREED: Cell<bool> = const { Cell::new(false) };
}

unsafe extern "system" fn procedure(w: HWND, msg: u32, a: WPARAM, b: LPARAM) -> LRESULT {
    let c = consent::colors(DARK.get());
    let scale = SCALE.get();
    match msg {
        WM_COMMAND => {
            let id = (a & 0xffff) as i32;
            if a >> 16 == 0
                && matches!(id, DECLINE | AGREE)
                && b != 0
                && b as HWND == GetDlgItem(w, id)
            {
                AGREED.set(id == AGREE);
                DestroyWindow(w);
            }
            return 0;
        }
        WM_PAINT => {
            let mut ps = std::mem::zeroed();
            let dc = BeginPaint(w, &mut ps);
            SetDCBrushColor(dc, rgb(c.panel));
            FillRect(dc, &ps.rcPaint, GetStockObject(DC_BRUSH) as _);
            let size = px(64, scale);
            let logo = Picture::load(include_bytes!("../assets/badge128.png"));
            let canvas = Canvas::new(dc, size, size, scale, DARK.get());
            canvas.fill([0, 0, 64, 64], 0, c.panel);
            canvas.picture(&logo, [0, 0, 64, 64], None, false);
            BitBlt(
                dc,
                px((WIDTH - 64) / 2, scale),
                px(32, scale),
                size,
                size,
                canvas.dc,
                0,
                0,
                SRCCOPY,
            );
            EndPaint(w, &ps);
            return 0;
        }
        WM_CTLCOLORSTATIC => {
            let dc = a as HDC;
            SetBkColor(dc, rgb(c.panel));
            SetTextColor(
                dc,
                rgb(if GetDlgCtrlID(b as HWND) == NOTE {
                    c.note
                } else {
                    c.text
                }),
            );
            SetDCBrushColor(dc, rgb(c.panel));
            return GetStockObject(DC_BRUSH) as _;
        }
        WM_DRAWITEM if b != 0 => {
            let item = &*(b as *const DRAWITEMSTRUCT);
            let primary = item.CtlID == AGREE as u32;
            let (width, label, fill, fg) = if primary {
                (288, consent::ACCEPT, consent::PRIMARY, 0xffffff)
            } else {
                (220, consent::EXIT, c.secondary, c.text)
            };
            let area = [0, 0, width, 46];
            let (x, y) = (item.rcItem.right, item.rcItem.bottom);
            let mut canvas = Canvas::new(item.hDC, x, y, scale, DARK.get());
            canvas.fill(area, 0, c.panel);
            canvas.fill(area, 10, fill);
            if item.itemState & ODS_FOCUS != 0 {
                canvas.fill(inset(area, 3), 8, fg);
                canvas.fill(inset(area, 5), 6, fill);
            }
            let offset = if item.itemState & ODS_SELECTED != 0 {
                1
            } else {
                0
            };
            canvas.text([0, offset, width, 46], label, 16, true, fg, DT_CENTER);
            BitBlt(item.hDC, 0, 0, x, y, canvas.dc, 0, 0, SRCCOPY);
            return 1;
        }
        _ => {}
    }
    DefWindowProcW(w, msg, a, b)
}

// Keep the main window, workers and updater uninitialized until a real button activation.
pub unsafe fn prompt() -> bool {
    let dark = match fs::read_to_string(theme_file()).as_deref() {
        Ok("Dark") => true,
        Ok("Light") => false,
        _ => system_dark(),
    };
    DARK.set(dark);
    AGREED.set(false);
    let scale = (GetDpiForSystem() as f32 / 96.)
        .min((GetSystemMetrics(SM_CXSCREEN) - 40) as f32 / WIDTH as f32)
        .min((GetSystemMetrics(SM_CYSCREEN) - 105) as f32 / HEIGHT as f32);
    SCALE.set(scale);
    let instance = GetModuleHandleW(null());
    let class = wide("QuenduDockAgreement");
    let mut wc: WNDCLASSW = std::mem::zeroed();
    wc.hInstance = instance;
    wc.hIcon = LoadIconW(instance, 1 as _);
    wc.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
    wc.lpszClassName = class.as_ptr();
    wc.lpfnWndProc = Some(procedure);
    if RegisterClassW(&wc) == 0 {
        return false;
    }
    let style = WS_CAPTION | WS_SYSMENU | WS_CLIPCHILDREN;
    let mut rect = RECT {
        left: 0,
        top: 0,
        right: px(WIDTH, scale),
        bottom: px(HEIGHT, scale),
    };
    AdjustWindowRect(&mut rect, style, 0);
    let (width, height) = (rect.right - rect.left, rect.bottom - rect.top);
    let mut token = 0;
    let mut init: GdiplusStartupInput = std::mem::zeroed();
    init.GdiplusVersion = 1;
    if GdiplusStartup(&mut token, &init, null_mut()) != 0 {
        return false;
    }
    let w = CreateWindowExW(
        0,
        class.as_ptr(),
        wide("QuenduDock").as_ptr(),
        style,
        (GetSystemMetrics(SM_CXSCREEN) - width) / 2,
        (GetSystemMetrics(SM_CYSCREEN) - height) / 2,
        width,
        height,
        null_mut(),
        null_mut(),
        instance,
        null(),
    );
    if w.is_null() {
        GdiplusShutdown(token);
        return false;
    }
    let flag = dark as i32;
    DwmSetWindowAttribute(w, 20, (&flag as *const i32).cast(), 4);
    let bg = rgb(consent::colors(dark).panel);
    DwmSetWindowAttribute(w, 35, (&bg as *const u32).cast(), 4);

    let mut fonts = Vec::new();
    for (id, text, [x, y, dx, dy], size) in [
        (104, consent::TITLE, [44, 106, 520, 42], 27),
        (105, consent::RULES, [44, 166, 520, 204], 17),
        (NOTE, consent::NOTICE, [44, 377, 520, 49], 15),
        (DECLINE, consent::EXIT, [44, 440, 220, 46], 16),
        (AGREE, consent::ACCEPT, [276, 440, 288, 46], 16),
    ] {
        let button = matches!(id, DECLINE | AGREE);
        let style = if button {
            WS_TABSTOP | BS_OWNERDRAW as u32
        } else if id == 104 {
            1
        } else {
            0
        };
        let child = CreateWindowExW(
            0,
            wide(if button { "BUTTON" } else { "STATIC" }).as_ptr(),
            wide(text).as_ptr(),
            WS_CHILD | WS_VISIBLE | style,
            px(x, scale),
            px(y, scale),
            px(dx, scale),
            px(dy, scale),
            w,
            id as HMENU,
            instance,
            null(),
        );
        if child.is_null() {
            DestroyWindow(w);
            break;
        }
        let f = font(px(size, scale), id == 104 || button);
        fonts.push(f);
        SendMessageW(child, WM_SETFONT, f as usize, 0);
    }
    if IsWindow(w) != 0 {
        ShowWindow(w, SW_SHOW);
        SetFocus(GetDlgItem(w, DECLINE));
        let mut msg: MSG = std::mem::zeroed();
        while IsWindow(w) != 0 && GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            if msg.message == WM_KEYDOWN {
                match msg.wParam as u16 {
                    VK_ESCAPE => break,
                    VK_RETURN => {
                        let focus = GetFocus();
                        if focus == GetDlgItem(w, AGREE) || focus == GetDlgItem(w, DECLINE) {
                            SendMessageW(focus, BM_CLICK, 0, 0);
                        }
                        continue;
                    }
                    VK_TAB => {
                        let id = if GetFocus() == GetDlgItem(w, DECLINE) {
                            AGREE
                        } else {
                            DECLINE
                        };
                        SetFocus(GetDlgItem(w, id));
                        continue;
                    }
                    _ => {}
                }
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        if IsWindow(w) != 0 {
            DestroyWindow(w);
        }
    }
    for f in fonts {
        DeleteObject(f);
    }
    GdiplusShutdown(token);
    AGREED.get()
}
