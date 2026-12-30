#![windows_subsystem = "windows"]
use std::{
    cell::Cell,
    fs,
    mem::{size_of, zeroed},
    path::PathBuf,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::{DataExchange::*, LibraryLoader::*, Memory::*, Registry::*, Threading::*},
    UI::{HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
};
const APP: &str = "MinimalColorPicker";
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const TRAY: u32 = WM_APP + 1;
const DEFAULT: (u32, u32) = (MOD_CONTROL | MOD_SHIFT, 68);
const SIZES: [i32; 4] = [1, 3, 5, 15];
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn config() -> PathBuf {
    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default())
        .join(APP)
        .join("settings.txt")
}
fn valid((m, k): (u32, u32)) -> bool {
    m > 0 && m & !7 == 0 && (matches!(k,48..=57|65..=90|112..=123))
}
fn label((m, k): (u32, u32)) -> String {
    let mut s = String::new();
    for (bit, name) in [
        (MOD_CONTROL, "Ctrl+"),
        (MOD_ALT, "Alt+"),
        (MOD_SHIFT, "Shift+"),
    ] {
        if m & bit != 0 {
            s += name
        }
    }
    if k >= 112 {
        s += &format!("F{}", k - 111)
    } else {
        s.push(k as u8 as char)
    }
    s
}
fn parse(s: &str) -> ((u32, u32), i32) {
    let mut n = s.split_whitespace().map(|v| v.parse::<u32>().unwrap_or(0));
    let key = (n.next().unwrap_or_default(), n.next().unwrap_or_default());
    let size = n.next().unwrap_or(1) as i32;
    (
        if valid(key) { key } else { DEFAULT },
        if SIZES.contains(&size) { size } else { 1 },
    )
}
#[derive(Clone, Copy)]
struct Frame {
    dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}
thread_local! {
 static KEY:Cell<(u32,u32)>=Cell::new(DEFAULT);
 static ID:Cell<i32>=Cell::new(0);
 static SIZE:Cell<i32>=Cell::new(1);
 static FRAME:Cell<Option<Frame>>=Cell::new(None);
 static RECORD:Cell<bool>=Cell::new(false);
 static ICON:Cell<HICON>=Cell::new(null_mut());
 static TASKBAR:Cell<u32>=Cell::new(0);
 static TOAST:Cell<bool>=Cell::new(false);
}
unsafe fn warn(h: HWND, s: &str) {
    MessageBoxW(
        h,
        wide(s).as_ptr(),
        wide(APP).as_ptr(),
        MB_OK | MB_ICONWARNING,
    );
}
unsafe fn save(h: HWND) {
    let p = config();
    let (m, k) = KEY.get();
    if fs::create_dir_all(p.parent().unwrap())
        .and_then(|_| fs::write(p, format!("{m} {k} {}", SIZE.get())))
        .is_err()
    {
        warn(h, "Ayarlar kaydedilemedi.")
    }
}
unsafe fn register(h: HWND, key: (u32, u32)) -> bool {
    let old = ID.get();
    if old != 0 && key == KEY.get() {
        return true;
    }
    let new = if old == 1 { 2 } else { 1 };
    if RegisterHotKey(h, new, key.0 | MOD_NOREPEAT, key.1) == 0 {
        return false;
    }
    if old != 0 {
        UnregisterHotKey(h, old);
    }
    ID.set(new);
    KEY.set(key);
    true
}
unsafe fn startup() -> bool {
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let mut buf = [0u16; 2048];
    let mut bytes = (buf.len() * 2) as u32;
    if RegGetValueW(
        HKEY_CURRENT_USER,
        wide(RUN).as_ptr(),
        wide(APP).as_ptr(),
        RRF_RT_REG_SZ,
        null_mut(),
        buf.as_mut_ptr().cast(),
        &mut bytes,
    ) != 0
    {
        return false;
    }
    let value =
        String::from_utf16_lossy(&buf[..buf.iter().position(|c| *c == 0).unwrap_or(buf.len())]);
    value
        .trim()
        .trim_end_matches(" --startup")
        .trim_matches('"')
        .eq_ignore_ascii_case(&exe.to_string_lossy())
}
unsafe fn toggle(h: HWND) {
    let run = wide(RUN);
    let name = wide(APP);
    let result = if startup() {
        RegDeleteKeyValueW(HKEY_CURRENT_USER, run.as_ptr(), name.as_ptr())
    } else {
        let Ok(exe) = std::env::current_exe() else {
            return;
        };
        let value = wide(&format!("\"{}\" --startup", exe.display()));
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            run.as_ptr(),
            name.as_ptr(),
            REG_SZ,
            value.as_ptr().cast(),
            (value.len() * 2) as u32,
        )
    };
    if result != 0 {
        warn(h, "Başlangıç ayarı değiştirilemedi.")
    }
}
unsafe fn tray(h: HWND, action: u32) {
    let mut n: NOTIFYICONDATAW = zeroed();
    n.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    n.hWnd = h;
    n.uID = 1;
    n.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
    n.uCallbackMessage = TRAY;
    n.hIcon = ICON.get();
    let tip = wide(&format!(
        "Minimal Color Picker • {}",
        if ID.get() == 0 {
            "Kısayol atanmadı".into()
        } else {
            label(KEY.get())
        }
    ));
    n.szTip[..tip.len()].copy_from_slice(&tip);
    Shell_NotifyIconW(action, &n);
}
unsafe fn cursor() -> POINT {
    let mut p = zeroed();
    GetCursorPos(&mut p);
    p
}
unsafe fn monitor(p: POINT) -> RECT {
    let mut m: MONITORINFO = zeroed();
    m.cbSize = size_of::<MONITORINFO>() as u32;
    GetMonitorInfoW(MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST), &mut m);
    m.rcMonitor
}
fn covers_monitor(client: RECT, screen: RECT) -> bool {
    screen.right > screen.left
        && screen.bottom > screen.top
        && client.left <= screen.left
        && client.top <= screen.top
        && client.right >= screen.right
        && client.bottom >= screen.bottom
}

// Called only at shortcut time. Client bounds exclude invisible resize borders
// and the title bar of a normally maximized window.
unsafe fn foreground_fullscreen(own: HWND) -> bool {
    let win = GetForegroundWindow();
    if win.is_null()
        || win == own
        || win == GetShellWindow()
        || win == GetDesktopWindow()
        || IsIconic(win) != 0
    {
        return false;
    }
    let mut class = [0u16; 64];
    let len = GetClassNameW(win, class.as_mut_ptr(), class.len() as i32);
    if matches!(
        String::from_utf16_lossy(&class[..len as usize]).as_str(),
        "WorkerW" | "Progman" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
    ) {
        return false;
    }
    let mut client = zeroed();
    if GetClientRect(win, &mut client) == 0 {
        return false;
    }
    MapWindowPoints(win, null_mut(), &mut client as *mut RECT as *mut POINT, 2);
    let mut info: MONITORINFO = zeroed();
    info.cbSize = size_of::<MONITORINFO>() as u32;
    GetMonitorInfoW(MonitorFromWindow(win, MONITOR_DEFAULTTONEAREST), &mut info) != 0
        && covers_monitor(client, info.rcMonitor)
}

unsafe fn menu(h: HWND) {
    let menu = CreatePopupMenu();
    let sub = CreatePopupMenu();
    let item = |menu, flags, id, s: &str| AppendMenuW(menu, flags, id, wide(s).as_ptr());
    let checked = |v| if v { MF_CHECKED } else { 0 };
    let key = if ID.get() != 0 {
        label(KEY.get())
    } else {
        "Kısayol atanmadı".into()
    };
    item(menu, 0, 1, &format!("Renk seç\t{key}"));
    item(menu, 0, 2, "Kısayol ata…");
    for (i, n) in SIZES.iter().enumerate() {
        item(
            sub,
            checked(*n == SIZE.get()),
            10 + i,
            &format!("{n} × {n}"),
        );
    }
    item(menu, MF_POPUP, sub as usize, "Örnek boyutu");
    item(menu, checked(startup()), 3, "Windows ile başlat");
    item(menu, MF_SEPARATOR, 0, "");
    item(menu, 0, 4, "Çıkış");
    let p = cursor();
    SetForegroundWindow(h);
    let cmd = TrackPopupMenu(
        menu,
        TPM_RETURNCMD | TPM_RIGHTBUTTON,
        p.x,
        p.y,
        0,
        h,
        null(),
    );
    DestroyMenu(menu);
    PostMessageW(h, WM_NULL, 0, 0);
    match cmd {
        1 => start(h),
        2 => {
            RECORD.set(true);
            let m = monitor(p);
            SetWindowPos(
                h,
                HWND_TOPMOST,
                (m.left + m.right - 440) / 2,
                (m.top + m.bottom - 128) / 2,
                440,
                128,
                SWP_SHOWWINDOW,
            );
            SetForegroundWindow(h);
            SetFocus(h);
            InvalidateRect(h, null(), 0);
        }
        3 => toggle(h),
        4 => {
            DestroyWindow(h);
        }
        10..=13 => {
            SIZE.set(SIZES[cmd as usize - 10]);
            save(h)
        }
        _ => (),
    }
}
unsafe fn start(h: HWND) {
    if FRAME.get().is_some() || RECORD.get() {
        return;
    }
    dismiss(h);
    let (x, y, w, b) = (
        GetSystemMetrics(SM_XVIRTUALSCREEN),
        GetSystemMetrics(SM_YVIRTUALSCREEN),
        GetSystemMetrics(SM_CXVIRTUALSCREEN),
        GetSystemMetrics(SM_CYVIRTUALSCREEN),
    );
    let screen = GetDC(null_mut());
    let dc = CreateCompatibleDC(screen);
    let bmp = CreateCompatibleBitmap(screen, w, b);
    let old = SelectObject(dc, bmp);
    let ok = !bmp.is_null()
        && !old.is_null()
        && BitBlt(dc, 0, 0, w, b, screen, x, y, SRCCOPY | CAPTUREBLT) != 0;
    ReleaseDC(null_mut(), screen);
    FRAME.set(Some(Frame {
        dc,
        bmp,
        old,
        x,
        y,
        w,
        h: b,
    }));
    if !ok {
        dismiss(h);
        warn(h, "Ekran görüntüsü alınamadı.");
        return;
    }
    SetWindowPos(h, HWND_TOPMOST, x, y, w, b, SWP_SHOWWINDOW);
    SetForegroundWindow(h);
    SetFocus(h);
    SetCursor(null_mut());
    InvalidateRect(h, null(), 0);
}
unsafe fn dismiss(h: HWND) {
    RECORD.set(false);
    TOAST.set(false);
    KillTimer(h, 1);
    PREVIOUS.set(None);
    let frame = FRAME.take();
    ShowWindow(h, SW_HIDE);
    if let Some(f) = frame {
        SelectObject(f.dc, f.old);
        DeleteObject(f.bmp);
        DeleteDC(f.dc);
        SetCursor(LoadCursorW(null_mut(), IDC_ARROW));
    }
}
fn direction(k: u16) -> Option<(i32, i32)> {
    match k {
        VK_LEFT => Some((-1, 0)),
        VK_RIGHT => Some((1, 0)),
        VK_UP => Some((0, -1)),
        VK_DOWN => Some((0, 1)),
        _ => None,
    }
}
fn average(pixels: impl Iterator<Item = u32>) -> u32 {
    let (mut r, mut g, mut b, mut n) = (0, 0, 0, 0);
    for c in pixels.filter(|c| *c != u32::MAX) {
        r += c & 255;
        g += (c >> 8) & 255;
        b += (c >> 16) & 255;
        n += 1;
    }
    let n = n.max(1);
    (r / n) | ((g / n) << 8) | ((b / n) << 16)
}
fn hex(c: u32) -> String {
    format!(
        "#{:02X}{:02X}{:02X}",
        c & 255,
        (c >> 8) & 255,
        (c >> 16) & 255
    )
}
fn ink(c: u32) -> u32 {
    let linear = |v: u32| {
        let x = (v & 255) as f64 / 255.0;
        if x <= 0.04045 {
            x / 12.92
        } else {
            ((x + 0.055) / 1.055).powf(2.4)
        }
    };
    let luminance = 0.2126 * linear(c) + 0.7152 * linear(c >> 8) + 0.0722 * linear(c >> 16);
    if luminance > 0.17912878 {
        0
    } else {
        0xffffff
    }
}
unsafe fn color(f: Frame, p: POINT) -> u32 {
    let r = SIZE.get() / 2;
    average(
        (-r..=r)
            .flat_map(|dy| (-r..=r).map(move |dx| GetPixel(f.dc, p.x - f.x + dx, p.y - f.y + dy))),
    )
}
unsafe fn copy(h: HWND, s: &str) -> bool {
    if OpenClipboard(h) == 0 {
        return false;
    }
    let value = wide(s);
    let mem = GlobalAlloc(GMEM_MOVEABLE, value.len() * 2);
    let ptr = GlobalLock(mem) as *mut u16;
    let mut ok = false;
    if !ptr.is_null() {
        ptr.copy_from_nonoverlapping(value.as_ptr(), value.len());
        GlobalUnlock(mem);
        ok = EmptyClipboard() != 0 && !SetClipboardData(13, mem).is_null();
    }
    if !ok {
        GlobalFree(mem);
    }
    CloseClipboard();
    ok
}
unsafe fn choose(h: HWND, f: Frame) {
    let p = cursor();
    let s = hex(color(f, p));
    dismiss(h);
    if !copy(h, &s) {
        warn(h, "Panoya kopyalanamadı.");
        return;
    }
    let m = monitor(p);
    TOAST.set(true);
    SetWindowPos(
        h,
        HWND_TOPMOST,
        (p.x + 16).min(m.right - 130),
        (p.y + 18).min(m.bottom - 42),
        130,
        42,
        SWP_SHOWWINDOW | SWP_NOACTIVATE,
    );
    InvalidateRect(h, null(), 0);
    SetTimer(h, 1, 700, None);
}
// Repaint only the previous and next loupe regions during movement.
thread_local! {static PREVIOUS: Cell<Option<RECT>> = Cell::new(None);}
unsafe fn moved(h: HWND) {
    if let Some(f) = FRAME.get() {
        let p = cursor();
        let (x, y) = (p.x - f.x, p.y - f.y);
        let area = RECT {
            left: x - 172,
            top: y - 204,
            right: x + 172,
            bottom: y + 204,
        };
        if let Some(old) = PREVIOUS.replace(Some(area)) {
            InvalidateRect(h, &old, 0);
        } else {
            InvalidateRect(h, null(), 0);
        }
        InvalidateRect(h, &area, 0);
    }
}
unsafe fn paint(h: HWND) {
    let mut ps = zeroed();
    let dc = BeginPaint(h, &mut ps);
    let black = GetStockObject(BLACK_BRUSH) as HBRUSH;
    let white = GetStockObject(WHITE_BRUSH) as HBRUSH;
    SetBkMode(dc, TRANSPARENT as i32);
    SetTextColor(dc, 0xffffff);
    SelectObject(dc, GetStockObject(DEFAULT_GUI_FONT));
    let text = |s: &str, mut r: RECT| {
        DrawTextW(
            dc,
            wide(s).as_ptr(),
            -1,
            &mut r,
            DT_CENTER | DT_SINGLELINE | DT_VCENTER,
        );
    };
    let rect = |left, top, right, bottom| RECT {
        left,
        top,
        right,
        bottom,
    };
    if let Some(f) = FRAME.get() {
        let p = cursor();
        let m = monitor(p);
        let x = p.x - f.x;
        let y = p.y - f.y;
        let left = if p.x + 170 < m.right { x + 20 } else { x - 170 };
        let top = if p.y + 202 < m.bottom {
            y + 20
        } else {
            y - 202
        };
        BitBlt(dc, 0, 0, f.w, f.h, f.dc, 0, 0, SRCCOPY);
        FillRect(dc, &rect(left, top, left + 150, top + 182), black);
        StretchBlt(
            dc,
            left + 3,
            top + 3,
            144,
            144,
            f.dc,
            x - 4,
            y - 4,
            9,
            9,
            SRCCOPY,
        );
        for (d, brush) in [(8, white), (9, black)] {
            FrameRect(
                dc,
                &rect(left + 75 - d, top + 75 - d, left + 75 + d, top + 75 + d),
                brush,
            );
        }
        let sample = color(f, p);
        let strip = rect(left + 1, top + 147, left + 149, top + 181);
        SetDCBrushColor(dc, sample);
        FillRect(dc, &strip, GetStockObject(DC_BRUSH));
        SetTextColor(dc, ink(sample));
        text(
            &format!("{}   {}×{}", hex(sample), SIZE.get(), SIZE.get()),
            strip,
        );
        FrameRect(dc, &rect(left, top, left + 150, top + 182), white);
        FrameRect(dc, &rect(x - 3, y - 3, x + 4, y + 4), black);
        FrameRect(dc, &rect(x - 2, y - 2, x + 3, y + 3), white);
    } else {
        let mut r = zeroed();
        GetClientRect(h, &mut r);
        FillRect(dc, &r, black);
        FrameRect(dc, &r, white);
        if RECORD.get() {
            text("Yeni kısayola basın", rect(0, 10, 440, 44));
            text(
                "Ctrl, Alt veya Shift ile bir harf, rakam ya da F1–F12",
                rect(0, 44, 440, 78),
            );
            text(
                &format!(
                    "Mevcut: {}     •     Esc ile iptal",
                    if ID.get() != 0 {
                        label(KEY.get())
                    } else {
                        "Yok".into()
                    }
                ),
                rect(0, 80, 440, 115),
            );
        } else {
            text("Kopyalandı", r)
        }
    }
    EndPaint(h, &ps);
}
unsafe extern "system" fn window(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_CREATE => {
            tray(h, NIM_ADD);
        }
        TRAY => match l as u32 {
            WM_LBUTTONUP => start(h),
            WM_RBUTTONUP => menu(h),
            _ => (),
        },
        WM_HOTKEY if w as i32 == ID.get() => {
            if !foreground_fullscreen(h) {
                start(h)
            }
        }
        WM_SETCURSOR if FRAME.get().is_some() => {
            SetCursor(null_mut());
            return 1;
        }
        WM_MOUSEMOVE if FRAME.get().is_some() => {
            moved(h);
        }
        WM_LBUTTONDOWN => {
            if let Some(f) = FRAME.get() {
                choose(h, f)
            }
        }
        WM_CLOSE if FRAME.get().is_none() && !RECORD.get() => {
            DestroyWindow(h);
        }
        WM_RBUTTONDOWN | WM_CLOSE | WM_DISPLAYCHANGE => dismiss(h),
        WM_TIMER if TOAST.get() => dismiss(h),
        WM_ACTIVATE if w & 65535 == 0 && (RECORD.get() || FRAME.get().is_some()) => dismiss(h),
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            let k = w as u16;
            if k == VK_ESCAPE {
                dismiss(h)
            } else if RECORD.get() {
                let mut m = 0;
                for (vk, flag) in [
                    (VK_CONTROL, MOD_CONTROL),
                    (VK_MENU, MOD_ALT),
                    (VK_SHIFT, MOD_SHIFT),
                ] {
                    if GetKeyState(vk as i32) < 0 {
                        m |= flag
                    }
                }
                let key = (m, w as u32);
                if valid(key) {
                    dismiss(h);
                    if register(h, key) {
                        save(h);
                        tray(h, NIM_MODIFY)
                    } else {
                        warn(
                            h,
                            "Bu kısayol kullanılamıyor. Başka bir kombinasyon deneyin.",
                        )
                    }
                }
            } else if let Some(f) = FRAME.get() {
                if k == VK_RETURN {
                    choose(h, f)
                } else if let Some((dx, dy)) = direction(k) {
                    let p = cursor();
                    SetCursorPos(p.x + dx, p.y + dy);
                    moved(h);
                }
            }
        }
        WM_PAINT => paint(h),
        WM_DESTROY => {
            dismiss(h);
            UnregisterHotKey(h, ID.get());
            tray(h, NIM_DELETE);
            PostQuitMessage(0);
        }
        _ if msg == TASKBAR.get() && msg != 0 => {
            tray(h, NIM_ADD);
        }
        _ => return DefWindowProcW(h, msg, w, l),
    }
    0
}
fn main() {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let mutex = CreateMutexW(null(), 0, wide("Local\\MinimalColorPickerRust").as_ptr());
        if mutex.is_null() || GetLastError() == ERROR_ALREADY_EXISTS {
            return;
        }
        let (key, n) = parse(&fs::read_to_string(config()).unwrap_or_default());
        KEY.set(key);
        SIZE.set(n);
        let instance = GetModuleHandleW(null());
        let name = wide("MinimalColorPickerRust");
        // Prefer the multi-resolution group added by icon.py. A plain cargo
        // build can still use the embedded PNG from the ICO directory.
        let mut icon = LoadImageW(
            instance,
            1usize as *const u16,
            IMAGE_ICON,
            32,
            32,
            LR_DEFAULTCOLOR,
        );
        if icon.is_null() {
            let data = include_bytes!("../logo.ico");
            let count = u16::from_le_bytes([data[4], data[5]]) as usize;
            if let Some(entry) = data[6..].chunks_exact(16).take(count).find(|e| e[0] == 32) {
                let offset = u32::from_le_bytes(entry[12..16].try_into().unwrap()) as usize;
                let len = u32::from_le_bytes(entry[8..12].try_into().unwrap());
                icon =
                    CreateIconFromResourceEx(data[offset..].as_ptr(), len, 1, 0x30000, 32, 32, 0);
            }
        }
        ICON.set(if icon.is_null() {
            LoadIconW(null_mut(), IDI_APPLICATION)
        } else {
            icon
        });
        TASKBAR.set(RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()));
        let class = WNDCLASSW {
            lpfnWndProc: Some(window),
            hInstance: instance,
            lpszClassName: name.as_ptr(),
            hIcon: ICON.get(),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            ..zeroed()
        };
        RegisterClassW(&class);
        let h = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            name.as_ptr(),
            wide(APP).as_ptr(),
            WS_POPUP,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        if h.is_null() {
            return;
        }
        register(h, key);
        tray(h, NIM_MODIFY);
        let mut msg = zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        CloseHandle(mutex);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fullscreen_bounds() {
        let screen = RECT {
            left: -1920,
            top: 0,
            right: 0,
            bottom: 1080,
        };
        assert!(covers_monitor(screen, screen));
        assert!(covers_monitor(
            RECT {
                right: 1920,
                ..screen
            },
            screen
        ));
        assert!(!covers_monitor(RECT { top: 30, ..screen }, screen));
        assert!(!covers_monitor(
            RECT {
                bottom: 1040,
                ..screen
            },
            screen
        ));
        assert!(!covers_monitor(
            RECT {
                left: -1919,
                ..screen
            },
            screen
        ));
    }
    #[test]
    fn config_round_trip() {
        assert_eq!(parse("3 80 15"), ((3, 80), 15));
        assert_eq!(parse("0 10 4"), (DEFAULT, 1));
        assert_eq!(label(DEFAULT), "Ctrl+Shift+D");
    }
    #[test]
    fn one_pixel() {
        for (i, k) in [VK_LEFT, VK_RIGHT, VK_UP, VK_DOWN].iter().enumerate() {
            assert_eq!(
                direction(*k).unwrap(),
                [(-1, 0), (1, 0), (0, -1), (0, 1)][i]
            );
        }
        assert_eq!(direction(VK_ESCAPE), None);
    }
    #[test]
    fn contrast() {
        assert_eq!(ink(0xe7e7e7), 0);
        assert_eq!(ink(0xff0000), 0xffffff);
        assert_eq!(ink(0x00ff00), 0);
        assert_eq!(ink(0x101010), 0xffffff);
    }
    #[test]
    fn colors() {
        assert_eq!(hex(average([0x332211].into_iter())), "#112233");
        assert_eq!(
            hex(average([0xff, 0xff0000, u32::MAX].into_iter())),
            "#7F007F"
        );
    }
}
