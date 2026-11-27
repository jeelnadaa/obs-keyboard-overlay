mod abi;
mod source;
use abi::{Handle, Str};
#[no_mangle]
pub extern "C" fn obs_module_set_pointer(_: Handle) {}
#[no_mangle]
pub extern "C" fn obs_module_ver() -> u32 {
    (33 << 24) | 1
}
#[no_mangle]
pub extern "C" fn obs_module_name() -> Str {
    c"Chibi Agent Overlay".as_ptr()
}
#[no_mangle]
pub extern "C" fn obs_module_load() -> bool {
    unsafe { source::register() };
    true
}
