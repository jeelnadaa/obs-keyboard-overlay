use reyna_core::{input::Listener, *};
use std::{
    io,
    mem::{size_of, zeroed},
    path::Path,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::{LibraryLoader::GetModuleHandleW, Registry::*, Threading::*},
    UI::{Controls::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
};
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
const TRAY: u32 = WM_APP + 1;
const PICK: u32 = WM_APP + 8;
const KEY: u32 = WM_APP + 9;
const CANCEL: u32 = WM_APP + 10;
const SCALE: u32 = WM_APP + 11;
const END_SCALE: u32 = WM_APP + 12;
thread_local! {
 static LAYOUT:std::cell::Cell<(&'static str,u32)>=const{std::cell::Cell::new(("gaming",512))};
 static CAPTURING:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};
 static DRAG:std::cell::Cell<Option<(i32,i32,i32,i32)>>=const{std::cell::Cell::new(None)};
}
fn xy(l: LPARAM) -> (i32, i32) {
    (l as i16 as i32, (l >> 16) as i16 as i32)
}
unsafe fn canvas(h: HWND, x: i32, y: i32) -> (f32, f32) {
    let mut r = RECT::default();
    GetClientRect(h, &mut r);
    (
        x as f32 * LAYOUT.get().1 as f32 / r.right.max(1) as f32,
        y as f32 * HEIGHT as f32 / r.bottom.max(1) as f32,
    )
}
unsafe fn grip(h: HWND, x: i32, y: i32) -> bool {
    let mut r = RECT::default();
    GetClientRect(h, &mut r);
    x >= r.right - 20 && y >= r.bottom - 20
}
fn drag_width(start: (i32, i32, i32, i32), x: i32, y: i32) -> i32 {
    let (sx, sy, w, h) = start;
    let dx = x - sx;
    let dy = (y - sy) * w / h.max(1);
    (w + if dx.abs() >= dy.abs() { dx } else { dy }).clamp(260, 2400)
}
const LOCK: u32 = WM_APP + 7;
const MENU: u32 = WM_APP + 2;
const RESTORE_ICON: u32 = WM_APP + 4;
const FRAME: u32 = WM_APP + 5;
const ADJUST: u32 = WM_APP + 6;
static TASKBAR: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
const MOVED: u32 = WM_APP + 3;
unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if TASKBAR.get() == Some(&m) {
        PostMessageW(h, RESTORE_ICON, 0, 0);
        return 0;
    }
    match m {
        WM_NCHITTEST if GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TRANSPARENT == 0 => {
            let mut r = zeroed();
            GetWindowRect(h, &mut r);
            let x = l as i16 as i32;
            let y = (l >> 16) as i16 as i32;
            let (x, y) = (x - r.left, y - r.top);
            let (cx, cy) = canvas(h, x, y);
            if Renderer::lock_hit(cx, cy)
                || slot_at(LAYOUT.get().0, cx, cy).is_some()
                || grip(h, x, y)
            {
                HTCLIENT as isize
            } else {
                HTCAPTION as isize
            }
        }
        WM_LBUTTONDOWN if GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TRANSPARENT == 0 => {
            let (x, y) = xy(l);
            if grip(h, x, y) {
                let mut r = RECT::default();
                GetClientRect(h, &mut r);
                DRAG.set(Some((x, y, r.right, r.bottom)));
                SetCapture(h);
                PostMessageW(h, CANCEL, 0, 0);
            } else {
                SetFocus(h);
            }
            0
        }
        WM_MOUSEMOVE if DRAG.get().is_some() => {
            let (x, y) = xy(l);
            PostMessageW(h, SCALE, drag_width(DRAG.get().unwrap(), x, y) as usize, 0);
            0
        }
        WM_CAPTURECHANGED if DRAG.take().is_some() => {
            PostMessageW(h, END_SCALE, 0, 0);
            0
        }
        WM_LBUTTONUP if GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TRANSPARENT == 0 => {
            let (x, y) = xy(l);
            if let Some(d) = DRAG.take() {
                PostMessageW(h, SCALE, drag_width(d, x, y) as usize, 0);
                ReleaseCapture();
                PostMessageW(h, END_SCALE, 0, 0);
            } else {
                let (cx, cy) = canvas(h, x, y);
                if Renderer::lock_hit(cx, cy) {
                    PostMessageW(h, LOCK, 0, 0);
                } else {
                    PostMessageW(h, PICK, 0, l);
                }
            }
            0
        }
        WM_KEYDOWN | WM_SYSKEYDOWN
            if GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TRANSPARENT == 0
                && CAPTURING.get() =>
        {
            if l & (1 << 30) != 0 {
                return 0;
            }
            if let Some(code) = scan_code(w as u32, (l as u32 >> 16) & 0x1ff) {
                PostMessageW(h, KEY, code as usize, 0);
            }
            0
        }
        WM_NCLBUTTONDOWN | WM_KILLFOCUS => {
            PostMessageW(h, CANCEL, 0, 0);
            DefWindowProcW(h, m, w, l)
        }
        WM_NCRBUTTONUP => {
            PostMessageW(h, CANCEL, 0, 0);
            PostMessageW(h, MENU, 0, 0);
            0
        }
        WM_EXITSIZEMOVE => {
            PostMessageW(h, MOVED, 0, 0);
            0
        }
        TRAY => {
            if [WM_RBUTTONUP, WM_CONTEXTMENU, WM_LBUTTONUP].contains(&(l as u32)) {
                PostMessageW(h, MENU, 0, 0);
            }
            0
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(h, m, w, l),
    }
}
struct Surface {
    dc: HDC,
    bmp: HBITMAP,
    bits: *mut u8,
    old: HGDIOBJ,
    w: i32,
    h: i32,
}
impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bmp);
            DeleteDC(self.dc);
        }
    }
}
fn bitmap_info(w: i32, h: i32) -> BITMAPINFO {
    unsafe {
        let mut info: BITMAPINFO = zeroed();
        info.bmiHeader = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            ..zeroed()
        };
        info
    }
}
impl Surface {
    unsafe fn new(w: i32, h: i32) -> io::Result<Self> {
        let dc = CreateCompatibleDC(null_mut());
        let mut bits = null_mut();
        let bmp = CreateDIBSection(
            dc,
            &bitmap_info(w, h),
            DIB_RGB_COLORS,
            &mut bits,
            null_mut(),
            0,
        );
        if dc.is_null() || bmp.is_null() {
            DeleteDC(dc);
            return Err(io::Error::last_os_error());
        }
        let old = SelectObject(dc, bmp);
        Ok(Self {
            dc,
            bmp,
            bits: bits.cast(),
            old,
            w,
            h,
        })
    }
    unsafe fn present(&self, hwnd: HWND, r: &mut Renderer, c: &Config, edit: bool) {
        let frame = &r.frame;
        let sw = frame.width() as i32;
        let sh = frame.height() as i32;
        assert_eq!((sw, sh), (self.w, self.h));
        let pixels = std::slice::from_raw_parts_mut(self.bits, frame.data().len());
        for (dest, src) in pixels
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(frame.data().as_chunks::<4>().0)
        {
            *dest = [src[2], src[1], src[0], src[3]];
        }
        let saved_position = POINT { x: c.x, y: c.y };
        UpdateLayeredWindow(
            hwnd,
            null_mut(),
            if edit { null() } else { &saved_position },
            &SIZE {
                cx: self.w,
                cy: self.h,
            },
            self.dc,
            &POINT::default(),
            0,
            &BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as _,
                BlendFlags: 0,
                SourceConstantAlpha: (c.opacity.clamp(30, 100) as u32 * 255 / 100) as u8,
                AlphaFormat: AC_SRC_ALPHA as _,
            },
            ULW_ALPHA,
        );
    }
}
unsafe fn startup(set: Option<bool>) -> bool {
    let path = wide("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    let name = wide("ReynaOverlay");
    match set {
        Some(true) => {
            if let Ok(exe) = std::env::current_exe() {
                let value = wide(&format!("\"{}\"", exe.display()));
                RegSetKeyValueW(
                    HKEY_CURRENT_USER,
                    path.as_ptr(),
                    name.as_ptr(),
                    REG_SZ,
                    value.as_ptr() as _,
                    (value.len() * 2) as u32,
                );
            }
        }
        Some(false) => {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, path.as_ptr(), name.as_ptr());
        }
        None => {}
    }
    RegGetValueW(
        HKEY_CURRENT_USER,
        path.as_ptr(),
        name.as_ptr(),
        RRF_RT_REG_SZ,
        null_mut(),
        null_mut(),
        null_mut(),
    ) == 0
}
unsafe fn character_menu(options: &[(String, String)], active: &str) -> HMENU {
    let menu = CreatePopupMenu();
    for (i, (id, name)) in options.iter().enumerate() {
        let flags = MF_STRING | if active == id { MF_CHECKED } else { 0 };
        AppendMenuW(menu, flags, 100 + i, wide(name).as_ptr());
    }
    menu
}
unsafe fn menu(h: HWND, c: &Config, edit: bool, characters: &[(String, String)]) -> usize {
    let m = CreatePopupMenu();
    let item = |m: HMENU, id: usize, s: &str, on: bool| {
        AppendMenuW(
            m,
            MF_STRING | if on { MF_CHECKED } else { 0 },
            id,
            wide(s).as_ptr(),
        );
    };
    item(
        m,
        1,
        if edit {
            "Lock position    Ctrl+Shift+F9"
        } else {
            "Move overlay…    Ctrl+Shift+F9"
        },
        false,
    );
    let agents = character_menu(characters, &c.theme);
    AppendMenuW(m, MF_POPUP, agents as usize, wide("Character").as_ptr());
    let groups = [
        (
            "Keyboard layout",
            vec!["Gaming essentials", "Full 100%", "TKL", "65%"],
            10,
            ["gaming", "full", "tkl", "65"]
                .iter()
                .position(|s| *s == c.layout),
        ),
        (
            "RGB lighting",
            vec![
                "Character lighting",
                "Rainbow wave",
                "Input reactive",
                "Static color",
            ],
            20,
            ["empress", "rainbow", "reactive", "static"]
                .iter()
                .position(|s| *s == c.rgb),
        ),
        (
            "Opacity",
            vec!["30%", "40%", "50%", "60%", "70%", "80%", "90%", "100%"],
            30,
            Some(c.opacity.clamp(30, 100) as usize / 10 - 3),
        ),
        (
            "Overlay width",
            vec!["480 px", "640 px", "800 px", "960 px", "1200 px"],
            40,
            [480, 640, 800, 960, 1200]
                .iter()
                .position(|v| *v == c.width),
        ),
    ];
    for (title, opts, base, current) in groups {
        let sub = CreatePopupMenu();
        for (i, s) in opts.iter().enumerate() {
            item(sub, base + i, s, current == Some(i))
        }
        AppendMenuW(m, MF_POPUP, sub as usize, wide(title).as_ptr());
    }
    item(m, 2, "Hide during fullscreen", c.hide_fullscreen);
    item(m, 3, "Start with Windows", startup(None));
    item(m, 6, "Adjust size and opacity…", false);
    item(m, 4, "Open config.json", false);
    item(m, 7, "Check for updates", false);
    item(m, 5, "Exit", false);
    let mut pt = zeroed();
    GetCursorPos(&mut pt);
    SetForegroundWindow(h);
    let n = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, pt.x, pt.y, 0, h, null()) as usize;
    DestroyMenu(m);
    PostMessageW(h, WM_NULL, 0, 0);
    n
}
unsafe fn fullscreen(h: HWND) -> bool {
    let fg = GetForegroundWindow();
    if fg.is_null() || fg == h || fg == GetShellWindow() || fg == GetDesktopWindow() {
        return false;
    }
    let mut r = zeroed();
    GetWindowRect(fg, &mut r);
    let mut mi: MONITORINFO = zeroed();
    mi.cbSize = size_of::<MONITORINFO>() as u32;
    GetMonitorInfoW(MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST), &mut mi) != 0
        && r.left <= mi.rcMonitor.left
        && r.top <= mi.rcMonitor.top
        && r.right >= mi.rcMonitor.right
        && r.bottom >= mi.rcMonitor.bottom
}
unsafe extern "system" fn adjust_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if m == WM_HSCROLL {
        let control = l as HWND;
        let id = GetDlgCtrlID(control);
        const TBM_GETPOS: u32 = WM_USER;
        let value = SendMessageW(control, TBM_GETPOS, 0, 0);
        PostMessageW(GetWindow(h, GW_OWNER), ADJUST, id as usize, value);
        return 0;
    }
    DefWindowProcW(h, m, w, l)
}
unsafe fn sliders(owner: HWND, c: &Config, instance: HINSTANCE) {
    let class = wide("ReynaSliderPanel");
    let prev = FindWindowW(class.as_ptr(), null());
    if !prev.is_null() {
        SetForegroundWindow(prev);
        return;
    }
    let wc = WNDCLASSW {
        lpfnWndProc: Some(adjust_proc),
        lpszClassName: class.as_ptr(),
        hInstance: instance,
        hCursor: LoadCursorW(null_mut(), IDC_ARROW),
        hbrBackground: (COLOR_BTNFACE + 1) as _,
        ..zeroed()
    };
    RegisterClassW(&wc);
    InitCommonControlsEx(&INITCOMMONCONTROLSEX {
        dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
        dwICC: ICC_BAR_CLASSES,
    });
    let h = CreateWindowExW(
        WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
        class.as_ptr(),
        wide("Overlay size and opacity").as_ptr(),
        WS_CAPTION | WS_SYSMENU,
        CW_USEDEFAULT,
        CW_USEDEFAULT,
        320,
        165,
        owner,
        null_mut(),
        instance,
        null(),
    );
    for (row, title, min, max, val) in [
        (0, "Opacity (%)", 30, 100, c.opacity as i32),
        (1, "Width (pixels)", 260, 2400, c.width),
    ] {
        CreateWindowExW(
            0,
            wide("STATIC").as_ptr(),
            wide(title).as_ptr(),
            WS_CHILD | WS_VISIBLE,
            12,
            9 + row * 52,
            270,
            18,
            h,
            null_mut(),
            instance,
            null(),
        );
        let bar = CreateWindowExW(
            0,
            wide("msctls_trackbar32").as_ptr(),
            null(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | TBS_TOOLTIPS,
            8,
            27 + row * 52,
            286,
            28,
            h,
            (row + 1) as _,
            instance,
            null(),
        );
        SendMessageW(bar, TBM_SETRANGEMIN, 0, min);
        SendMessageW(bar, TBM_SETRANGEMAX, 0, max);
        SendMessageW(bar, TBM_SETPOS, 1, val as isize);
    }
    ShowWindow(h, SW_SHOW);
    SetForegroundWindow(h);
}
pub(crate) unsafe fn run(base: &Path, mirror: Option<&crate::MirrorState>) -> Result<(), String> {
    use std::sync::atomic::Ordering;
    use windows_sys::Win32::UI::HiDpi::*;
    if mirror.is_some() {
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    } else {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    let mut cfg = Settings::open(base);
    let listener = Listener::start().map_err(|e| e.to_string())?;
    let mut render = Renderer::new(assets(base), &cfg.value)?;
    let class = if mirror.is_some() {
        wide(&format!("ReynaObsMirror{}", GetCurrentThreadId()))
    } else {
        wide("ReynaDesktopOverlay")
    };
    let title = wide("Chibi Agent Overlay");
    let inst = GetModuleHandleW(null());
    let wc = WNDCLASSW {
        lpfnWndProc: Some(proc),
        hInstance: inst,
        lpszClassName: class.as_ptr(),
        hCursor: LoadCursorW(null_mut(), IDC_ARROW),
        ..zeroed()
    };
    RegisterClassW(&wc);
    let styles =
        WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE;
    let h = CreateWindowExW(
        styles,
        class.as_ptr(),
        title.as_ptr(),
        WS_POPUP,
        cfg.value.x,
        cfg.value.y,
        800,
        322,
        null_mut(),
        null_mut(),
        inst,
        null(),
    );
    if h.is_null() {
        return Err(io::Error::last_os_error().to_string());
    }
    if let Some(state) = mirror {
        if SetWindowDisplayAffinity(h, WDA_EXCLUDEFROMCAPTURE) == 0 {
            let e = io::Error::last_os_error();
            DestroyWindow(h);
            UnregisterClassW(class.as_ptr(), inst);
            return Err(format!(
                "Could not exclude the desktop overlay from screen capture: {e}"
            ));
        }
        state.hwnd.store(h as isize, Ordering::Release);
    }
    let mut icon: NOTIFYICONDATAW = zeroed();
    icon.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    icon.hWnd = h;
    icon.uID = 1;
    icon.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
    icon.uCallbackMessage = TRAY;
    icon.hIcon = LoadIconW(null_mut(), IDI_APPLICATION);
    let tip = if mirror.is_some() {
        wide("Chibi overlay (OBS) — click to move or lock")
    } else {
        title.clone()
    };
    icon.szTip[..tip.len()].copy_from_slice(&tip);
    Shell_NotifyIconW(NIM_ADD, &icon);
    TASKBAR.get_or_init(|| RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()));
    RegisterHotKey(h, 1, MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT, VK_F9 as u32);
    let mut edit = false;
    let mut surface: Option<Surface> = None;
    let mut msg = zeroed();
    let mut hidden = true;
    let clock = CreateWaitableTimerExW(
        null(),
        null(),
        CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
        TIMER_ALL_ACCESS,
    );
    if clock.is_null() {
        return Err(io::Error::last_os_error().to_string());
    }
    let mut due = std::time::Instant::now();
    loop {
        if mirror.is_some_and(|m| m.stop.load(Ordering::Acquire)) {
            break;
        }
        if PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) == 0 {
            let wait = due.saturating_duration_since(std::time::Instant::now());
            if !wait.is_zero() {
                let ticks = -((wait.as_nanos() / 100).max(1) as i64);
                SetWaitableTimer(clock, &ticks, 0, None, null(), 0);
                MsgWaitForMultipleObjectsEx(1, &clock, u32::MAX, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
                continue;
            }
            msg.message = FRAME;
        }
        match msg.message {
            WM_QUIT => break,
            RESTORE_ICON => {
                Shell_NotifyIconW(NIM_ADD, &icon);
            }
            PICK if edit => {
                let (x, y) = xy(msg.lParam);
                let (cx, cy) = canvas(h, x, y);
                render.select_slot(&cfg.value.layout, cx, cy);
                CAPTURING.set(render.is_binding());
            }
            KEY if edit => {
                CAPTURING.set(false);
                let layout = LAYOUT.get().0.to_owned();
                render
                    .commit_binding(&mut cfg, &layout, msg.wParam as u16)
                    .map_err(|e| e.to_string())?;
            }
            CANCEL => {
                CAPTURING.set(false);
                render.cancel_binding();
            }
            SCALE if edit => {
                cfg.value.width = (msg.wParam as i32).clamp(260, 2400);
            }
            END_SCALE if edit => {
                cfg.save().map_err(|e| e.to_string())?;
            }
            ADJUST => {
                if msg.wParam == 1 {
                    cfg.value.opacity = msg.lParam.clamp(30, 100) as u8;
                } else {
                    cfg.value.width = msg.lParam.clamp(260, 2400) as i32;
                }
                cfg.save().map_err(|e| e.to_string())?;
            }
            FRAME => {
                cfg.poll();
                // OBS controls the artwork. The desktop profile owns monitor position and size.
                let mut from_source;
                let c = if let Some(m) = mirror {
                    from_source = m.config.lock().unwrap().clone();
                    from_source.x = cfg.value.x;
                    from_source.y = cfg.value.y;
                    from_source.width = cfg.value.width;
                    from_source.opacity = cfg.value.opacity;
                    from_source.bindings = cfg.value.bindings.clone();
                    &from_source
                } else {
                    &cfg.value
                };
                LAYOUT.set((
                    match c.layout.as_str() {
                        "gaming" => "gaming",
                        "65" => "65",
                        "tkl" => "tkl",
                        _ => "full",
                    },
                    Renderer::width(c),
                ));
                let rate = match c.fps {
                    30 => 30,
                    120 => 120,
                    _ => 60,
                };
                let interval = std::time::Duration::from_secs_f64(1. / rate as f64);
                due += interval;
                if due < std::time::Instant::now() {
                    due = std::time::Instant::now() + interval;
                }
                let hide = !edit && c.hide_fullscreen && fullscreen(h);
                if hide != hidden {
                    ShowWindow(h, if hide { SW_HIDE } else { SW_SHOWNOACTIVATE });
                    hidden = hide
                }
                if hide {
                    due = std::time::Instant::now() + std::time::Duration::from_millis(200);
                    continue;
                }
                render.set_output_width(c.width.clamp(260, 2400) as u32);
                if !render.draw(c, &mut listener.snapshot(c.peak_reset_seconds), cursor()) {
                    continue;
                }
                let w = c.width.clamp(260, 2400);
                let ht = render.frame.height() as i32;
                if surface.as_ref().is_none_or(|s| s.w != w || s.h != ht) {
                    surface = Some(Surface::new(w, ht).map_err(|e| e.to_string())?);
                }
                if edit {
                    render.placement_controls();
                }
                surface.as_ref().unwrap().present(h, &mut render, c, edit);
            }
            WM_HOTKEY | MENU | LOCK => {
                if msg.message == LOCK && !edit {
                    continue;
                }
                let choices = if msg.message == MENU && mirror.is_none() {
                    characters(&assets(base))
                } else {
                    Vec::new()
                };
                let n = if msg.message == MENU && mirror.is_none() {
                    menu(h, &cfg.value, edit, &choices)
                } else {
                    1
                };
                let c = &mut cfg.value;
                match n {
                    0 => continue,
                    1 => {
                        if edit {
                            let mut r = zeroed();
                            if GetWindowRect(h, &mut r) != 0 {
                                c.x = r.left;
                                c.y = r.top;
                                c.width = r.right - r.left;
                            }
                            cfg.save().map_err(|e| e.to_string())?;
                        }
                        CAPTURING.set(false);
                        render.cancel_binding();
                        edit = !edit;
                        SetWindowLongW(
                            h,
                            GWL_EXSTYLE,
                            (if edit {
                                styles & !(WS_EX_TRANSPARENT | WS_EX_NOACTIVATE)
                            } else {
                                styles
                            }) as i32,
                        );
                        SetWindowPos(
                            h,
                            null_mut(),
                            0,
                            0,
                            0,
                            0,
                            SWP_NOZORDER
                                | SWP_NOMOVE
                                | SWP_NOSIZE
                                | SWP_NOACTIVATE
                                | SWP_FRAMECHANGED,
                        );
                        continue;
                    }
                    2 => c.hide_fullscreen = !c.hide_fullscreen,
                    3 => {
                        startup(Some(!startup(None)));
                        continue;
                    }
                    4 => {
                        let _ = std::process::Command::new("notepad.exe")
                            .arg(&cfg.path)
                            .spawn();
                        continue;
                    }
                    5 => break,
                    7 => {
                        reyna_core::update::launch(base);
                        continue;
                    }
                    6 => {
                        sliders(h, c, inst);
                        continue;
                    }
                    n if n >= 100 && n - 100 < choices.len() => {
                        c.theme = choices[n - 100].0.clone()
                    }
                    10..=13 => {
                        let old = Renderer::width(c) as i32;
                        c.layout = ["gaming", "full", "tkl", "65"][n - 10].into();
                        c.width = (c.width.clamp(260, 2400) * Renderer::width(c) as i32 / old)
                            .clamp(260, 2400);
                    }
                    20..=23 => c.rgb = ["empress", "rainbow", "reactive", "static"][n - 20].into(),
                    30..=37 => c.opacity = ((n - 30) * 10 + 30) as u8,
                    40..=44 => c.width = [480, 640, 800, 960, 1200][n - 40],
                    _ => continue,
                }
                cfg.save().map_err(|e| e.to_string())?;
            }
            MOVED => {
                let mut rect = zeroed();
                GetWindowRect(h, &mut rect);
                cfg.value.x = rect.left;
                cfg.value.y = rect.top;
                cfg.value.width = rect.right - rect.left;
                cfg.save().map_err(|e| e.to_string())?;
            }
            _ => {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }
    Shell_NotifyIconW(NIM_DELETE, &icon);
    UnregisterHotKey(h, 1);
    CloseHandle(clock);
    if let Some(m) = mirror {
        m.hwnd.store(0, Ordering::Release);
    }
    DestroyWindow(h);
    UnregisterClassW(class.as_ptr(), inst);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_characters_are_selectable_in_the_native_tray() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        let options = characters(&root);
        for active in ["reyna-chibi", "jett-chibi", "chamber-chibi", "omen-chibi"] {
            unsafe {
                let menu = character_menu(&options, active);
                for (idx, (id, name)) in options.iter().enumerate() {
                    let mut buf = [0u16; 64];
                    let n = GetMenuStringW(menu, idx as u32, buf.as_mut_ptr(), 64, MF_BYPOSITION);
                    assert_eq!(String::from_utf16_lossy(&buf[..n as usize]), *name);
                    assert_eq!(GetMenuItemID(menu, idx as i32) as usize, 100 + idx);
                    assert_eq!(
                        GetMenuState(menu, idx as u32, MF_BYPOSITION) & MF_CHECKED != 0,
                        id == active
                    );
                }
                assert!(options.iter().any(|(id, _)| id == active));
                DestroyMenu(menu);
            }
        }
    }
}
