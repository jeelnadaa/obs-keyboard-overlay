use serde::{Deserialize, Serialize};
use std::{
    fs, io,
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime},
};
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub bindings: std::collections::BTreeMap<String, std::collections::BTreeMap<u16, u16>>,
    pub layout: String,
    pub mouse_mode: String,
    pub sensitivity: f32,
    pub rgb: String,
    pub color: String,
    pub brightness: u8,
    pub speed: f32,
    pub glow_radius: f32,
    pub show_cps: bool,
    pub show_kps: bool,
    pub show_labels: bool,
    pub callouts: bool,
    pub empress: bool,
    pub soul_orb: bool,
    pub threshold: usize,
    pub peak_reset_seconds: u64,
    pub ability_keys: Vec<String>,
    pub character_scale: f32,
    pub theme: String,
    pub fps: u32,
    pub opacity: u8,
    pub width: i32,
    pub x: i32,
    pub y: i32,
    pub hide_fullscreen: bool,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            bindings: Default::default(),
            layout: "gaming".into(),
            mouse_mode: "spring".into(),
            sensitivity: 0.35,
            rgb: "empress".into(),
            color: "#ad66ff".into(),
            brightness: 80,
            speed: 1.,
            glow_radius: 4.,
            show_cps: true,
            show_kps: true,
            show_labels: true,
            callouts: true,
            empress: true,
            soul_orb: true,
            threshold: 8,
            peak_reset_seconds: 0,
            ability_keys: ["Q", "E", "C", "X"].map(String::from).to_vec(),
            character_scale: 1.,
            theme: "reyna-chibi".into(),
            fps: 60,
            opacity: 100,
            width: 512,
            x: 40,
            y: 60,
            hide_fullscreen: false,
        }
    }
}
pub(crate) fn sprite_prefix(id: &str) -> &str {
    match id {
        "chamber-chibi" => "chamber",
        "omen-chibi" => "omen",
        "jett-chibi" => "jett",
        _ => "reyna",
    }
}
pub fn characters(root: &Path) -> Vec<(String, String)> {
    let mut options: Vec<_> = fs::read_dir(root.join("themes"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let id = entry.file_name().into_string().ok()?;
            let title = match id.as_str() {
                "reyna-chibi" => "Reyna",
                "jett-chibi" => "Jett",
                "chamber-chibi" => "Chamber",
                "omen-chibi" => "Omen",
                other => other,
            }
            .to_owned();
            let body = format!("{}_body.png", sprite_prefix(&id));
            entry.path().join(body).is_file().then_some((id, title))
        })
        .collect();
    options.sort_by_key(|(id, title)| (id != "reyna-chibi", title.clone()));
    options
}
pub fn assets(base: &Path) -> PathBuf {
    for p in [
        base.join("assets"),
        base.join("../../data/obs-plugins/reyna-overlay/assets"),
        base.join("../../assets"),
    ] {
        if p.join("themes/reyna-chibi").is_dir() {
            return p;
        }
    }
    base.join("assets")
}
pub struct Settings {
    pub value: Config,
    pub path: PathBuf,
    stamp: Option<SystemTime>,
    checked: Instant,
}
impl Settings {
    pub fn open(base: &Path) -> Self {
        let local = base.join("config.json");
        let path = if local.exists() {
            local
        } else {
            PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default())
                .join("ReynaOverlay/config.json")
        };
        let mut s = Self {
            value: Config::default(),
            path,
            stamp: None,
            checked: Instant::now(),
        };
        if !s.path.exists() {
            let _ = s.save();
        }
        s.reload();
        s
    }
    pub(crate) fn reload(&mut self) -> bool {
        let stamp = fs::metadata(&self.path).and_then(|m| m.modified()).ok();
        if stamp == self.stamp {
            return false;
        }
        if let Some(v) = fs::read(&self.path)
            .ok()
            .and_then(|s| serde_json::from_slice(&s).ok())
        {
            self.value = v;
            self.stamp = stamp;
            true
        } else {
            false
        }
    }
    pub fn poll(&mut self) -> bool {
        if self.checked.elapsed() < Duration::from_millis(400) {
            return false;
        }
        self.checked = Instant::now();
        self.reload()
    }
    pub fn save(&mut self) -> io::Result<()> {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Storage::FileSystem::*;
        fs::create_dir_all(self.path.parent().unwrap())?;
        let tmp = self
            .path
            .with_extension(format!("{}.tmp", std::process::id()));
        fs::write(&tmp, serde_json::to_vec_pretty(&self.value)?)?;
        let wide = |p: &Path| {
            p.as_os_str()
                .encode_wide()
                .chain(Some(0))
                .collect::<Vec<_>>()
        };
        if unsafe {
            MoveFileExW(
                wide(&tmp).as_ptr(),
                wide(&self.path).as_ptr(),
                MOVEFILE_REPLACE_EXISTING,
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        self.stamp = fs::metadata(&self.path)?.modified().ok();
        Ok(())
    }
}
