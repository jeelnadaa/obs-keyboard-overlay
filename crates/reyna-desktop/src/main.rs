#![windows_subsystem = "windows"]
fn main() {
    let exe = std::env::current_exe().unwrap();
    if let Err(e) = reyna_desktop::run(exe.parent().unwrap()) {
        let msg: Vec<u16> = e.encode_utf16().chain(Some(0)).collect();
        unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW(
                std::ptr::null_mut(),
                msg.as_ptr(),
                windows_sys::w!("Chibi Reyna Overlay"),
                0x10,
            );
        }
    }
}
