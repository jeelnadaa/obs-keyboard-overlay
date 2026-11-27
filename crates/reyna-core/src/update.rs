use std::{os::windows::process::CommandExt, path::Path, process::Command};
use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR};

pub fn launch(package: &Path) {
    let result = package
        .join("update-overlay.ps1")
        .canonicalize()
        .and_then(|script| {
            let system = std::env::var_os("SystemRoot").ok_or(std::io::ErrorKind::NotFound)?;
            // Windows PowerShell does not accept extended-length paths for -File.
            let path = package.join(script.file_name().unwrap());
            Command::new(Path::new(&system).join("System32/WindowsPowerShell/v1.0/powershell.exe"))
                .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
                .arg(path)
                .arg("-HostProcessId")
                .arg(std::process::id().to_string())
                .creation_flags(0x08000000)
                .spawn()
        });
    if let Err(error) = result {
        let message: Vec<u16> = format!("Could not start the packaged updater. {error}")
            .encode_utf16()
            .chain(Some(0))
            .collect();
        unsafe {
            MessageBoxW(
                std::ptr::null_mut(),
                message.as_ptr(),
                windows_sys::w!("Overlay update"),
                MB_ICONERROR,
            );
        }
    }
}
