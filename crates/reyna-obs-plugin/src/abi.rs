//! OBS 33 libobs C ABI. Register the size of the prefix through key_click,
//! as supported by obs_register_source_s. No graphics pointers cross processes.
use std::ffi::{c_char, c_void};
pub type Handle = *mut c_void;
pub type Str = *const c_char;
#[repr(C)]
pub struct MouseEvent {
    pub modifiers: u32,
    pub x: i32,
    pub y: i32,
}
#[repr(C)]
pub struct KeyEvent {
    pub modifiers: u32,
    pub text: Str,
    pub native_modifiers: u32,
    pub native_scancode: u32,
    pub native_vkey: u32,
}
#[repr(C)]
pub struct SourceInfo {
    pub id: Str,
    pub kind: i32,
    pub flags: u32,
    pub name: unsafe extern "C" fn(Handle) -> Str,
    pub create: unsafe extern "C" fn(Handle, Handle) -> Handle,
    pub destroy: unsafe extern "C" fn(Handle),
    pub width: unsafe extern "C" fn(Handle) -> u32,
    pub height: unsafe extern "C" fn(Handle) -> u32,
    pub defaults: unsafe extern "C" fn(Handle),
    pub properties: unsafe extern "C" fn(Handle) -> Handle,
    pub update: unsafe extern "C" fn(Handle, Handle),
    pub visibility: [Option<unsafe extern "C" fn(Handle)>; 4],
    pub tick: Option<unsafe extern "C" fn(Handle, f32)>,
    pub render: unsafe extern "C" fn(Handle, Handle),
    // filter_video, filter_audio, enum_active_sources, save, load
    pub filter_and_save: [Option<unsafe extern "C" fn()>; 5],
    pub mouse_click: unsafe extern "C" fn(Handle, *const MouseEvent, i32, bool, u32),
    pub mouse_move_and_wheel: [Option<unsafe extern "C" fn()>; 2],
    pub focus: unsafe extern "C" fn(Handle, bool),
    pub key_click: unsafe extern "C" fn(Handle, *const KeyEvent, bool),
}
#[link(name = "obs", kind = "raw-dylib")]
extern "C" {
    pub fn obs_register_source_s(info: *const SourceInfo, size: usize);
    pub fn obs_properties_add_button(
        p: Handle,
        key: Str,
        label: Str,
        callback: unsafe extern "C" fn(Handle, Handle, Handle) -> bool,
    ) -> Handle;
    pub fn obs_properties_create() -> Handle;
    pub fn obs_properties_add_list(p: Handle, key: Str, label: Str, kind: i32, fmt: i32) -> Handle;
    pub fn obs_property_list_add_string(p: Handle, label: Str, value: Str) -> usize;
    pub fn obs_properties_add_color(p: Handle, key: Str, label: Str) -> Handle;
    pub fn obs_properties_add_bool(p: Handle, key: Str, label: Str) -> Handle;
    pub fn obs_properties_add_int_slider(
        p: Handle,
        key: Str,
        label: Str,
        min: i32,
        max: i32,
        step: i32,
    ) -> Handle;
    pub fn obs_properties_add_float_slider(
        p: Handle,
        key: Str,
        label: Str,
        min: f64,
        max: f64,
        step: f64,
    ) -> Handle;
    pub fn obs_data_set_default_string(s: Handle, key: Str, val: Str);
    pub fn obs_data_set_default_bool(s: Handle, key: Str, val: bool);
    pub fn obs_data_set_default_int(s: Handle, key: Str, val: i64);
    pub fn obs_data_set_default_double(s: Handle, key: Str, val: f64);
    pub fn obs_data_get_json(s: Handle) -> Str;
    pub fn obs_enter_graphics();
    pub fn obs_leave_graphics();
    pub fn gs_texture_create(
        w: u32,
        h: u32,
        format: i32,
        levels: u32,
        data: *const *const u8,
        flags: u32,
    ) -> Handle;
    pub fn gs_texture_set_image(tex: Handle, data: *const u8, stride: u32, invert: bool);
    pub fn gs_texture_destroy(tex: Handle);
    pub fn gs_effect_get_param_by_name(effect: Handle, name: Str) -> Handle;
    pub fn gs_effect_set_texture(param: Handle, tex: Handle);
    pub fn gs_draw_sprite(tex: Handle, flags: u32, w: u32, h: u32);
    pub fn gs_blend_state_push();
    pub fn gs_blend_state_pop();
    pub fn gs_blend_function(src: i32, dst: i32);
    pub fn blog(level: i32, fmt: Str, ...);
}
