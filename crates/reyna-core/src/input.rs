use std::{
    collections::{HashMap, HashSet, VecDeque},
    io,
    mem::{size_of, zeroed},
    ptr::{null, null_mut},
    sync::{mpsc, Arc, Mutex, Weak},
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::*,
    System::LibraryLoader::*,
    UI::{Input::*, WindowsAndMessaging::*},
};
#[derive(Default, Clone)]
pub struct Input {
    owners: HashSet<(usize, u16)>,
    pub held: HashMap<u16, Instant>,
    pub pressed: HashMap<u16, Instant>,
    pub released: HashMap<u16, Instant>,
    pub last_key: Option<(u16, Instant)>,
    pub buttons: [bool; 5],
    pub last_button: [Option<Instant>; 5],
    pub wheel: Option<(i16, Instant)>,
    pub motion: [f32; 2],
    pub changed: Option<Instant>,
    pub moved: Option<Instant>,
    presses: [VecDeque<Instant>; 3],
    pub peak: usize,
    pub peak_at: Option<Instant>,
}
impl Input {
    fn device_edge(&mut self, device: usize, id: u16, down: bool, now: Instant) {
        if down {
            if !self.owners.insert((device, id)) {
                return;
            }
        } else if !self.owners.remove(&(device, id))
            || self.owners.iter().any(|&(_, key)| key == id)
        {
            return;
        }
        if id >= 0x8000 {
            self.button((id - 0x8000) as usize, down, now)
        } else {
            self.key(id, down, now)
        }
    }
    fn remove_device(&mut self, device: usize) {
        let ids: Vec<_> = self
            .owners
            .iter()
            .filter_map(|&(d, k)| (d == device).then_some(k))
            .collect();
        for k in ids {
            self.device_edge(device, k, false, Instant::now())
        }
    }
    fn motion_by(&mut self, x: i32, y: i32, now: Instant) {
        if x == 0 && y == 0 {
            return;
        }
        let decay = self.moved.map_or(0., |t| {
            (-9. * now.saturating_duration_since(t).as_secs_f32()).exp()
        });
        self.motion = [
            (self.motion[0] * decay + x as f32).clamp(-2000., 2000.),
            (self.motion[1] * decay + y as f32).clamp(-2000., 2000.),
        ];
        self.moved = Some(now);
        self.changed = Some(now);
    }
    pub fn rates(&mut self, now: Instant, reset: u64) -> [usize; 3] {
        for q in &mut self.presses {
            while q
                .front()
                .is_some_and(|t| now.saturating_duration_since(*t) >= Duration::from_secs(1))
            {
                q.pop_front();
            }
        }
        let rates = self.presses.each_ref().map(VecDeque::len);
        let total = rates[0] + rates[1];
        if reset > 0
            && self
                .peak_at
                .is_some_and(|t| now.saturating_duration_since(t).as_secs() >= reset)
        {
            self.peak = 0;
            self.peak_at = None;
        }
        if total > self.peak {
            self.peak = total;
            self.peak_at = Some(now);
        }
        rates
    }
    pub fn key(&mut self, id: u16, down: bool, now: Instant) {
        if down {
            if self.held.contains_key(&id) {
                return;
            }
            self.changed = Some(now);
            self.held.insert(id, now);
            self.pressed.insert(id, now);
            self.last_key = Some((id, now));
            self.presses[2].push_back(now);
            self.rates(now, 0);
        } else if self.held.remove(&id).is_some() {
            self.changed = Some(now);
            self.released.insert(id, now);
        }
    }
    pub fn button(&mut self, i: usize, down: bool, now: Instant) {
        if self.buttons[i] != down && down {
            self.last_button[i] = Some(now);
            if i < 2 {
                self.presses[i].push_back(now);
                self.rates(now, 0);
            }
        }
        self.buttons[i] = down;
        self.changed = Some(now);
    }
}
pub struct Listener {
    pub state: Arc<Mutex<Input>>,
    window: isize,
    thread: Option<thread::JoinHandle<()>>,
}
static SHARED: Mutex<Weak<Listener>> = Mutex::new(Weak::new());
impl Listener {
    pub fn snapshot(&self, reset: u64) -> Input {
        let mut s = self.state.lock().unwrap();
        s.rates(Instant::now(), reset);
        s.clone()
    }
    pub fn start() -> io::Result<Arc<Self>> {
        let mut shared = SHARED.lock().unwrap();
        if let Some(s) = shared.upgrade() {
            return Ok(s);
        }
        let state = Arc::new(Mutex::new(Input::default()));
        let data = state.clone();
        let (tx, rx) = mpsc::sync_channel(1);
        let thread = thread::spawn(move || unsafe {
            let mut inst = null_mut();
            if GetModuleHandleExW(
                GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS
                    | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
                proc as *const () as _,
                &mut inst,
            ) == 0
            {
                let _ = tx.send(Err(io::Error::last_os_error()));
                return;
            }
            let class: Vec<u16> = format!("ReynaRaw{:p}", Arc::as_ptr(&data))
                .encode_utf16()
                .chain(Some(0))
                .collect();
            let wc = WNDCLASSW {
                lpfnWndProc: Some(proc),
                hInstance: inst,
                lpszClassName: class.as_ptr(),
                ..zeroed()
            };
            if RegisterClassW(&wc) == 0 {
                let _ = tx.send(Err(io::Error::last_os_error()));
                return;
            }
            let hwnd = CreateWindowExW(
                0,
                class.as_ptr(),
                class.as_ptr(),
                0,
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                null_mut(),
                inst,
                null(),
            );
            if !hwnd.is_null() {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, Arc::as_ptr(&data) as isize);
            }
            let mut devices: Vec<_> = [2, 6]
                .into_iter()
                .map(|usage| RAWINPUTDEVICE {
                    usUsagePage: 1,
                    usUsage: usage,
                    dwFlags: RIDEV_INPUTSINK | RIDEV_DEVNOTIFY,
                    hwndTarget: hwnd,
                })
                .collect();
            let mut count = 0;
            GetRegisteredRawInputDevices(
                null_mut(),
                &mut count,
                size_of::<RAWINPUTDEVICE>() as u32,
            );
            let mut existing = vec![RAWINPUTDEVICE::default(); count as usize];
            let enumerated = count == 0
                || GetRegisteredRawInputDevices(
                    existing.as_mut_ptr(),
                    &mut count,
                    size_of::<RAWINPUTDEVICE>() as u32,
                ) != u32::MAX;
            let mut hooks = Vec::new();
            HOOK_STATE.with(|state| state.set(Arc::as_ptr(&data)));
            let mut ok = enumerated && !hwnd.is_null();
            devices.retain(|d| {
                if !existing
                    .iter()
                    .any(|r| r.usUsagePage == 1 && (r.usUsage == d.usUsage || r.usUsage == 0))
                {
                    return true;
                }
                let hook = if d.usUsage == 2 {
                    SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_hook), inst, 0)
                } else {
                    SetWindowsHookExW(WH_KEYBOARD_LL, Some(key_hook), inst, 0)
                };
                if hook.is_null() {
                    ok = false
                } else {
                    hooks.push(hook)
                }
                false
            });
            if !ok
                || (!devices.is_empty()
                    && RegisterRawInputDevices(
                        devices.as_ptr(),
                        devices.len() as u32,
                        size_of::<RAWINPUTDEVICE>() as u32,
                    ) == 0)
            {
                let _ = tx.send(Err(io::Error::last_os_error()));
            } else {
                let _ = tx.send(Ok(hwnd as isize));
                let mut msg = zeroed();
                while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                // Remove only registrations still targeting our window.
                let mut n = 0;
                GetRegisteredRawInputDevices(
                    null_mut(),
                    &mut n,
                    size_of::<RAWINPUTDEVICE>() as u32,
                );
                let mut current = vec![RAWINPUTDEVICE::default(); n as usize];
                if n > 0
                    && GetRegisteredRawInputDevices(
                        current.as_mut_ptr(),
                        &mut n,
                        size_of::<RAWINPUTDEVICE>() as u32,
                    ) != u32::MAX
                {
                    for d in &mut devices {
                        if current.iter().any(|r| {
                            r.hwndTarget == hwnd && r.usUsagePage == 1 && r.usUsage == d.usUsage
                        }) {
                            d.dwFlags = RIDEV_REMOVE;
                            d.hwndTarget = null_mut();
                            RegisterRawInputDevices(d, 1, size_of::<RAWINPUTDEVICE>() as u32);
                        }
                    }
                }
            }
            for hook in hooks {
                UnhookWindowsHookEx(hook);
            }
            HOOK_STATE.with(|v| v.set(null()));
            DestroyWindow(hwnd);
            UnregisterClassW(class.as_ptr(), inst);
        });
        let window = match rx.recv().map_err(io::Error::other).and_then(|v| v) {
            Ok(w) => w,
            Err(error) => {
                let _ = thread.join();
                return Err(error);
            }
        };
        let s = Arc::new(Self {
            state,
            window,
            thread: Some(thread),
        });
        *shared = Arc::downgrade(&s);
        Ok(s)
    }
}
impl Drop for Listener {
    fn drop(&mut self) {
        unsafe {
            PostMessageW(self.window as HWND, WM_APP, 0, 0);
        }
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}
unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if m == WM_APP {
        PostQuitMessage(0);
        return 0;
    }
    if m == WM_INPUT_DEVICE_CHANGE && w == GIDC_REMOVAL as usize {
        let state = GetWindowLongPtrW(h, GWLP_USERDATA) as *const Mutex<Input>;
        if let Some(lock) = state.as_ref() {
            lock.lock().unwrap().remove_device(l as usize);
        }
        return 0;
    }
    if m == WM_INPUT {
        let state = GetWindowLongPtrW(h, GWLP_USERDATA) as *const Mutex<Input>;
        let mut raw: RAWINPUT = zeroed();
        let mut n = size_of::<RAWINPUT>() as u32;
        if !state.is_null()
            && GetRawInputData(
                l as HRAWINPUT,
                RID_INPUT,
                &mut raw as *mut _ as _,
                &mut n,
                size_of::<RAWINPUTHEADER>() as u32,
            ) != u32::MAX
        {
            let mut s = (*state).lock().unwrap();
            let now = Instant::now();
            if raw.header.dwType == RIM_TYPEKEYBOARD {
                let k = raw.data.keyboard;
                if k.VKey != 255 && (1..0xff).contains(&k.MakeCode) {
                    let id = if k.VKey == 0x13 {
                        0x245
                    } else {
                        k.MakeCode | (k.Flags & 6) << 7
                    };
                    s.device_edge(raw.header.hDevice as usize, id, k.Flags & 1 == 0, now);
                    if id == 0x245 {
                        s.device_edge(raw.header.hDevice as usize, id, false, now);
                    }
                }
            }
            if raw.header.dwType == RIM_TYPEMOUSE {
                let mouse = raw.data.mouse;
                let b = mouse.Anonymous.Anonymous;
                if mouse.usFlags & 1 == 0 && (mouse.lLastX != 0 || mouse.lLastY != 0) {
                    s.motion_by(mouse.lLastX, mouse.lLastY, now);
                }
                for i in 0..5 {
                    if b.usButtonFlags & (1 << (2 * i)) != 0 {
                        s.device_edge(raw.header.hDevice as usize, 0x8000 + i, true, now)
                    }
                    if b.usButtonFlags & (2 << (2 * i)) != 0 {
                        s.device_edge(raw.header.hDevice as usize, 0x8000 + i, false, now)
                    }
                }
                if b.usButtonFlags & 0x400 != 0 {
                    s.wheel = Some((b.usButtonData as i16, now));
                }
            }
        }
    }
    DefWindowProcW(h, m, w, l)
}
// Low-level observation is confined to the listener thread when another component
// owns a usage. Always forward the event, even when we do not recognize it.
thread_local! {static HOOK_STATE:std::cell::Cell<*const Mutex<Input>>=const{std::cell::Cell::new(null())}; static LAST_POINT:std::cell::Cell<Option<(i32,i32)>>=const{std::cell::Cell::new(None)};}
unsafe extern "system" fn key_hook(code: i32, w: usize, l: isize) -> isize {
    if code == 0 {
        HOOK_STATE.with(|v| {
            if let Some(state) = v.get().as_ref() {
                let k = &*(l as *const KBDLLHOOKSTRUCT);
                let id = if k.vkCode == 0x13 {
                    0x245
                } else {
                    k.scanCode as u16 | ((k.flags & LLKHF_EXTENDED) as u16) << 8
                };
                if k.scanCode != 0 {
                    state
                        .lock()
                        .unwrap()
                        .key(id, k.flags & LLKHF_UP == 0, Instant::now());
                }
            }
        });
    }
    CallNextHookEx(null_mut(), code, w, l)
}
unsafe extern "system" fn mouse_hook(code: i32, w: usize, l: isize) -> isize {
    if code == 0 {
        HOOK_STATE.with(|v| {
            if let Some(state) = v.get().as_ref() {
                let m = &*(l as *const MSLLHOOKSTRUCT);
                let mut s = state.lock().unwrap();
                let now = Instant::now();
                match w as u32 {
                    WM_MOUSEMOVE => LAST_POINT.with(|pos| {
                        if let Some((x, y)) = pos.replace(Some((m.pt.x, m.pt.y))) {
                            s.motion_by(m.pt.x - x, m.pt.y - y, now)
                        }
                    }),
                    WM_LBUTTONDOWN | WM_LBUTTONUP => s.button(0, w as u32 == WM_LBUTTONDOWN, now),
                    WM_RBUTTONDOWN | WM_RBUTTONUP => s.button(1, w as u32 == WM_RBUTTONDOWN, now),
                    WM_MBUTTONDOWN | WM_MBUTTONUP => s.button(2, w as u32 == WM_MBUTTONDOWN, now),
                    WM_XBUTTONDOWN | WM_XBUTTONUP => s.button(
                        if m.mouseData >> 16 == 1 { 3 } else { 4 },
                        w as u32 == WM_XBUTTONDOWN,
                        now,
                    ),
                    WM_MOUSEWHEEL => s.wheel = Some(((m.mouseData >> 16) as i16, now)),
                    _ => {}
                }
            }
        });
    }
    CallNextHookEx(null_mut(), code, w, l)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn device_removal_preserves_other_devices() {
        let mut state = Input::default();
        let now = Instant::now();
        state.device_edge(1, 17, true, now);
        state.device_edge(2, 17, true, now);
        state.device_edge(2, 0x8000, true, now);
        state.remove_device(1);
        assert!(state.held.contains_key(&17));
        state.remove_device(2);
        assert!(state.held.is_empty());
        assert!(!state.buttons[0]);
    }
    #[test]
    fn repeat_chord_and_window() {
        let mut s = Input::default();
        let t = Instant::now();
        s.key(17, true, t);
        s.key(17, true, t);
        s.key(30, true, t);
        s.button(0, true, t);
        s.button(1, true, t);
        assert_eq!(s.rates(t, 0), [1, 1, 2]);
        assert_eq!(s.rates(t + Duration::from_secs(1), 0), [0, 0, 0]);
        assert_eq!(s.peak, 2);
    }
}
