mod host;
use reyna_core::Config;
use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicIsize, Ordering},
        Arc, Mutex,
    },
    thread,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_CANCELMODE, WM_CLOSE};

pub fn run(base: &Path) -> Result<(), String> {
    unsafe { host::run(base, None) }
}
pub(crate) struct MirrorState {
    config: Mutex<Config>,
    stop: AtomicBool,
    hwnd: AtomicIsize,
}
pub struct DesktopMirror {
    state: Arc<MirrorState>,
    thread: Option<thread::JoinHandle<Result<(), String>>>,
}
impl DesktopMirror {
    pub fn start(base: PathBuf, config: Config) -> std::io::Result<Self> {
        let state = Arc::new(MirrorState {
            config: Mutex::new(config),
            stop: AtomicBool::new(false),
            hwnd: AtomicIsize::new(0),
        });
        let worker = state.clone();
        let thread = thread::Builder::new()
            .name("Reyna desktop mirror".into())
            .spawn(move || unsafe { host::run(&base, Some(&worker)) })?;
        Ok(Self {
            state,
            thread: Some(thread),
        })
    }
    pub fn update(&self, config: &Config) {
        let mut c = self.state.config.lock().unwrap();
        if *c != *config {
            *c = config.clone();
        }
    }
    pub fn finished(&mut self) -> Option<Result<(), String>> {
        if self.thread.as_ref().is_some_and(|t| t.is_finished()) {
            Some(
                self.thread
                    .take()
                    .unwrap()
                    .join()
                    .unwrap_or_else(|_| Err("Desktop window thread stopped".into())),
            )
        } else {
            None
        }
    }
}
impl Drop for DesktopMirror {
    fn drop(&mut self) {
        self.state.stop.store(true, Ordering::Release);
        let h = self.state.hwnd.load(Ordering::Acquire) as windows_sys::Win32::Foundation::HWND;
        if !h.is_null() {
            unsafe {
                PostMessageW(h, WM_CANCELMODE, 0, 0);
                PostMessageW(h, WM_CLOSE, 0, 0);
            }
        }
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}
