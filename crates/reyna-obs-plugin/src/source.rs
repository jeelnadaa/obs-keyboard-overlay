use crate::abi::*;
use reyna_core::{input::Listener, *};
use serde_json::Value;
use std::{
    ffi::{CStr, CString, OsString},
    os::windows::ffi::OsStringExt,
    path::PathBuf,
    ptr::{null, null_mut},
    sync::{Arc, Mutex},
};
use windows_sys::Win32::System::LibraryLoader::*;
fn base() -> PathBuf {
    unsafe {
        let mut module = null_mut();
        GetModuleHandleExW(
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
            base as *const () as _,
            &mut module,
        );
        let mut buf = vec![0; 32768];
        let n = GetModuleFileNameW(module, buf.as_mut_ptr(), buf.len() as u32);
        let mut p = PathBuf::from(OsString::from_wide(&buf[..n as usize]));
        p.pop();
        p
    }
}
fn arg(s: &str) -> CString {
    CString::new(s.replace('\0', "")).unwrap()
}
struct Source {
    showing: bool,
    mirror: Option<reyna_desktop::DesktopMirror>,
    mirror_failed: bool,
    settings: Settings,
    overrides: Value,
    config: Config,
    render: Renderer,
    input: Arc<Listener>,
    texture: usize,
    texture_width: u32,
    dirty: bool,
}
impl Source {
    fn output(&self) -> &str {
        self.overrides
            .get("output")
            .and_then(Value::as_str)
            .unwrap_or("stream")
    }
    fn sync_mirror(&mut self) {
        if !self.showing || !matches!(self.output(), "desktop" | "both") {
            self.mirror = None;
            self.mirror_failed = false;
            return;
        }
        if let Some(m) = &mut self.mirror {
            if let Some(result) = m.finished() {
                self.mirror_failed = true;
                self.mirror = None;
                if let Err(e) = result {
                    unsafe {
                        blog(100, c"[reyna-overlay] %s".as_ptr(), arg(&e).as_ptr());
                    }
                }
            } else {
                m.update(&self.config);
            }
            return;
        }
        if !self.mirror_failed {
            match reyna_desktop::DesktopMirror::start(base(), self.config.clone()) {
                Ok(m) => self.mirror = Some(m),
                Err(e) => {
                    self.mirror_failed = true;
                    unsafe {
                        blog(
                            100,
                            c"[reyna-overlay] %s".as_ptr(),
                            arg(&e.to_string()).as_ptr(),
                        );
                    }
                }
            }
        }
    }
}
fn merged(c: &Config, values: &Value) -> Config {
    let mut v = serde_json::to_value(c).unwrap();
    if let Some(obj) = values.as_object() {
        for (k, val) in obj {
            if k == "color" {
                if let Some(n) = val.as_u64() {
                    v[k] =
                        format!("#{:02x}{:02x}{:02x}", n & 255, n >> 8 & 255, n >> 16 & 255).into();
                }
            } else if v.get(k).is_some() {
                v[k] = val.clone();
            }
        }
    }
    serde_json::from_value(v).unwrap_or_else(|_| c.clone())
}
unsafe fn values(s: Handle) -> Value {
    let text = obs_data_get_json(s);
    if text.is_null() {
        return Value::Null;
    }
    serde_json::from_slice(CStr::from_ptr(text).to_bytes()).unwrap_or(Value::Null)
}
unsafe extern "C" fn name(_: Handle) -> Str {
    c"Chibi Agent Overlay".as_ptr()
}
unsafe extern "C" fn create(s: Handle, _: Handle) -> Handle {
    let p = base();
    let settings = Settings::open(&p);
    let overrides = values(s);
    let config = merged(&settings.value, &overrides);
    let build = || -> Result<Source, String> {
        Ok(Source {
            showing: false,
            mirror: None,
            mirror_failed: false,
            render: Renderer::new(assets(&p), &config)?,
            input: Listener::start().map_err(|e| e.to_string())?,
            texture: 0,
            texture_width: 0,
            dirty: true,
            settings,
            config,
            overrides,
        })
    };
    match build() {
        Ok(v) => Box::into_raw(Box::new(Mutex::new(v))) as _,
        Err(e) => {
            blog(100, c"[reyna-overlay] %s".as_ptr(), arg(&e).as_ptr());
            null_mut()
        }
    }
}
unsafe extern "C" fn destroy(data: Handle) {
    if data.is_null() {
        return;
    }
    let source = Box::from_raw(data as *mut Mutex<Source>)
        .into_inner()
        .unwrap();
    if source.texture != 0 {
        obs_enter_graphics();
        gs_texture_destroy(source.texture as _);
        obs_leave_graphics();
    }
}
unsafe extern "C" fn update(data: Handle, s: Handle) {
    if let Some(lock) = (data as *const Mutex<Source>).as_ref() {
        let mut v = lock.lock().unwrap();
        v.overrides = values(s);
        v.config = merged(&v.settings.value, &v.overrides);
        v.sync_mirror();
    }
}
unsafe extern "C" fn show(data: Handle) {
    if let Some(lock) = (data as *const Mutex<Source>).as_ref() {
        let mut s = lock.lock().unwrap();
        s.showing = true;
        s.sync_mirror();
    }
}
unsafe extern "C" fn hide(data: Handle) {
    if let Some(lock) = (data as *const Mutex<Source>).as_ref() {
        let mut s = lock.lock().unwrap();
        s.showing = false;
        s.sync_mirror();
    }
}
unsafe extern "C" fn width(data: Handle) -> u32 {
    (data as *const Mutex<Source>)
        .as_ref()
        .map(|s| Renderer::width(&s.lock().unwrap().config))
        .unwrap_or(800)
}
unsafe extern "C" fn height(_: Handle) -> u32 {
    HEIGHT
}
unsafe extern "C" fn tick(data: Handle, _: f32) {
    if let Some(lock) = (data as *const Mutex<Source>).as_ref() {
        let mut state = lock.lock().unwrap();
        let v = &mut *state;
        if v.settings.poll() {
            v.config = merged(&v.settings.value, &v.overrides)
        }
        v.sync_mirror();
        if v.output() == "desktop" {
            return;
        }
        v.render.set_output_width(Renderer::width(&v.config) * 2);
        v.dirty |= v.render.draw(
            &v.config,
            &mut v.input.snapshot(v.config.peak_reset_seconds),
            cursor(),
        );
    }
}
unsafe extern "C" fn render(data: Handle, effect: Handle) {
    if effect.is_null() || data.is_null() {
        return;
    }
    let mut v = (*(data as *const Mutex<Source>)).lock().unwrap();
    if v.output() == "desktop" {
        return;
    }
    let w = v.render.frame.width();
    if v.texture_width != w || v.texture == 0 {
        if v.texture != 0 {
            gs_texture_destroy(v.texture as _);
        }
        v.texture = gs_texture_create(w, v.render.frame.height(), 3, 1, null(), 2) as usize;
        v.texture_width = w;
    }
    let tex = v.texture as Handle;
    if tex.is_null() {
        return;
    }
    if v.dirty {
        gs_texture_set_image(tex, v.render.frame.data().as_ptr(), w * 4, false);
        v.dirty = false;
    }
    let param = gs_effect_get_param_by_name(effect, c"image".as_ptr());
    if !param.is_null() {
        gs_effect_set_texture(param, tex);
        gs_blend_state_push();
        gs_blend_function(1, 5);
        gs_draw_sprite(tex, 0, Renderer::width(&v.config), HEIGHT);
        gs_blend_state_pop();
    }
}
unsafe fn list(p: Handle, key: &str, title: &str, items: &[(&str, &str)]) {
    let l = obs_properties_add_list(p, arg(key).as_ptr(), arg(title).as_ptr(), 2, 3);
    for (val, text) in items {
        obs_property_list_add_string(l, arg(text).as_ptr(), arg(val).as_ptr());
    }
}
const SWITCHES: [(&str, &str); 4] = [
    ("show_cps", "CPS counter"),
    ("show_kps", "KPS counter"),
    ("show_labels", "Key labels"),
    ("empress", "High-CPS character effect"),
];
unsafe extern "C" fn check_update(_: Handle, _: Handle, _: Handle) -> bool {
    reyna_core::update::launch(&base().join("../../data/obs-plugins/reyna-overlay"));
    false
}
unsafe extern "C" fn properties(_: Handle) -> Handle {
    let p = obs_properties_create();
    obs_properties_add_button(
        p,
        c"update".as_ptr(),
        c"Check for plugin updates".as_ptr(),
        check_update,
    );
    list(
        p,
        "output",
        "Show overlay on",
        &[
            ("stream", "Stream only"),
            ("desktop", "My monitor only"),
            ("both", "My monitor and stream"),
        ],
    );
    list(
        p,
        "layout",
        "Keyboard layout",
        &[
            ("gaming", "Gaming essentials"),
            ("full", "Full 100%"),
            ("tkl", "TKL"),
            ("65", "65%"),
        ],
    );
    list(
        p,
        "mouse_mode",
        "Mouse movement",
        &[
            ("spring", "FPS delta spring"),
            ("absolute", "Absolute cursor"),
        ],
    );
    list(
        p,
        "rgb",
        "RGB lighting",
        &[
            ("empress", "Character lighting"),
            ("rainbow", "Rainbow wave"),
            ("reactive", "Input reactive"),
            ("static", "Static color"),
        ],
    );
    obs_properties_add_color(p, c"color".as_ptr(), c"Static color".as_ptr());
    obs_properties_add_int_slider(
        p,
        c"brightness".as_ptr(),
        c"Brightness (%)".as_ptr(),
        0,
        100,
        1,
    );
    for (k, title, lo, hi) in [
        ("sensitivity", "Mouse sensitivity", 0.01, 3.),
        ("speed", "Lighting speed", 0., 8.),
        ("character_scale", "Character scale", 0.55, 1.45),
    ] {
        obs_properties_add_float_slider(p, arg(k).as_ptr(), arg(title).as_ptr(), lo, hi, 0.01);
    }
    for (k, title) in SWITCHES {
        obs_properties_add_bool(p, arg(k).as_ptr(), arg(title).as_ptr());
    }
    let options = characters(&assets(&base()));
    list(
        p,
        "theme",
        "Character",
        &options
            .iter()
            .map(|(id, name)| (id.as_str(), name.as_str()))
            .collect::<Vec<_>>(),
    );
    p
}
unsafe extern "C" fn defaults(s: Handle) {
    obs_data_set_default_string(s, c"output".as_ptr(), c"stream".as_ptr());
    let c = Settings::open(&base()).value;
    let v = serde_json::to_value(&c).unwrap();
    for k in ["layout", "mouse_mode", "rgb", "theme"] {
        obs_data_set_default_string(s, arg(k).as_ptr(), arg(v[k].as_str().unwrap()).as_ptr());
    }
    for (k, _) in SWITCHES {
        obs_data_set_default_bool(s, arg(k).as_ptr(), v[k].as_bool().unwrap())
    }
    for k in ["sensitivity", "speed", "character_scale"] {
        obs_data_set_default_double(s, arg(k).as_ptr(), v[k].as_f64().unwrap())
    }
    obs_data_set_default_int(s, c"brightness".as_ptr(), c.brightness as i64);
    let n = i64::from_str_radix(c.color.trim_start_matches('#'), 16).unwrap_or(0xad66ff);
    obs_data_set_default_int(
        s,
        c"color".as_ptr(),
        0xff000000 | (n & 255) << 16 | (n & 0xff00) | (n >> 16 & 255),
    );
}
unsafe extern "C" fn mouse_click(
    data: Handle,
    e: *const MouseEvent,
    button: i32,
    up: bool,
    _: u32,
) {
    if data.is_null() || e.is_null() || !up || button != 0 {
        return;
    }
    let mut lock = (*(data as *const Mutex<Source>)).lock().unwrap();
    let v = &mut *lock;
    v.render
        .select_slot(&v.config.layout, (*e).x as f32, (*e).y as f32);
}
unsafe extern "C" fn focus(data: Handle, focused: bool) {
    if !focused {
        if let Some(lock) = (data as *const Mutex<Source>).as_ref() {
            lock.lock().unwrap().render.cancel_binding();
        }
    }
}
unsafe extern "C" fn key_click(data: Handle, e: *const KeyEvent, up: bool) {
    if up || data.is_null() || e.is_null() {
        return;
    }
    if let Some(code) = scan_code((*e).native_vkey, (*e).native_scancode) {
        let mut lock = (*(data as *const Mutex<Source>)).lock().unwrap();
        let v = &mut *lock;
        match v
            .render
            .commit_binding(&mut v.settings, &v.config.layout, code)
        {
            Ok(true) => v.config = merged(&v.settings.value, &v.overrides),
            Err(e) => blog(
                100,
                c"[reyna-overlay] Could not save key binding: %s".as_ptr(),
                arg(&e.to_string()).as_ptr(),
            ),
            _ => {}
        }
    }
}
pub unsafe fn register() {
    let info = SourceInfo {
        id: c"reyna_overlay".as_ptr(),
        kind: 0,
        flags: 1 | (1 << 5),
        name,
        create,
        destroy,
        width,
        height,
        defaults,
        properties,
        update,
        visibility: [None, None, Some(show), Some(hide)],
        tick: Some(tick),
        render,
        filter_and_save: [None; 5],
        mouse_click,
        mouse_move_and_wheel: [None; 2],
        focus,
        key_click,
    };
    obs_register_source_s(&info, std::mem::size_of::<SourceInfo>());
}
