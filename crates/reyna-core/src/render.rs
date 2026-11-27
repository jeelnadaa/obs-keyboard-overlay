use crate::{config::Config, input::Input};
use serde::Deserialize;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    time::Instant,
};
use tiny_skia::*;
pub const HEIGHT: u32 = 322;
#[derive(Clone, Deserialize)]
struct Key {
    label: String,
    #[serde(skip)]
    bound: u16,
    #[serde(skip)]
    legend: String,
    id: u16,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}
struct Art {
    sprites: HashMap<String, Pixmap>,
    glyphs: HashMap<String, Pixmap>,
}
impl Art {
    fn load(root: &Path, name: &str) -> Result<Self, String> {
        if !Path::new(name)
            .components()
            .all(|p| matches!(p, std::path::Component::Normal(_)))
            || Path::new(name).components().count() != 1
        {
            return Err("Invalid theme name".into());
        }
        let dir = root.join("themes").join(name);
        let mut sprites = HashMap::new();
        for s in [
            "aura",
            "counter",
            "mouse",
            "desk_base",
            "mousepad",
            "reyna_body",
            "reyna_head_idle",
            "reyna_head_blink",
            "reyna_head_empress",
            "reyna_hand_left",
            "reyna_hand_right",
            "reyna_hand_right_lmb",
            "reyna_hand_right_rmb",
            "reyna_hand_right_both",
        ] {
            let filename = s.replacen(
                "reyna_",
                &format!("{}_", crate::config::sprite_prefix(name)),
                1,
            );
            let file = dir.join(format!("{filename}.png"));
            let img = Pixmap::load_png(&file).map_err(|e| format!("{}: {e}", file.display()))?;
            sprites.insert(s.into(), img);
        }
        let mut focus = sprites["reyna_head_idle"].clone();
        focus.draw_pixmap(
            0,
            0,
            sprites["reyna_head_empress"].as_ref(),
            &PixmapPaint {
                opacity: 0.32,
                ..Default::default()
            },
            Transform::identity(),
            None,
        );
        sprites.insert("reyna_head_focus".to_owned(), focus);
        for name in [
            "standard",
            "movement",
            "ability",
            "pressed",
            "compact_graphite",
            "compact_porcelain",
            "compact_plum",
            "compact_lit",
            "compact_plate",
        ] {
            let specific = dir.join("keyboard").join(format!("{name}.png"));
            let path = if specific.is_file() {
                specific
            } else {
                root.join("keyboard").join(format!("{name}.png"))
            };
            let sheet = Pixmap::load_png(path).map_err(|e| e.to_string())?;
            sprites.insert(name.to_owned(), sheet);
        }
        let labels: Vec<String> =
            serde_json::from_slice(include_bytes!("../../../assets/fonts/legends.json")).unwrap();
        let atlas = Pixmap::load_png(root.join("fonts/legends.png")).map_err(|e| e.to_string())?;
        let cw = atlas.width() / labels.len() as u32;
        let ch = atlas.height();
        let mut glyphs = HashMap::new();
        for (i, label) in labels.into_iter().enumerate() {
            let cell = atlas
                .clone_rect(IntRect::from_xywh(i as i32 * cw as i32, 0, cw, ch).unwrap())
                .ok_or("Invalid legend atlas")?;
            let mut left = cw;
            let mut right = 0;
            for y in 0..ch {
                for x in 0..cw {
                    if cell.pixel(x, y).unwrap().alpha() > 0 {
                        left = left.min(x);
                        right = right.max(x);
                    }
                }
            }
            if right >= left {
                let mut ink = cell
                    .clone_rect(IntRect::from_xywh(left as i32, 0, right - left + 1, ch).unwrap())
                    .unwrap();
                for pixel in ink.data_mut().as_chunks_mut::<4>().0 {
                    let alpha = pixel[3] as u16;
                    for (channel, value) in pixel.iter_mut().zip([43u16, 34, 52]) {
                        *channel = (value * alpha / 255) as u8;
                    }
                }
                glyphs.insert(format!("ink_{label}"), ink);
                glyphs.insert(
                    label,
                    cell.clone_rect(
                        IntRect::from_xywh(left as i32, 0, right - left + 1, ch).unwrap(),
                    )
                    .unwrap(),
                );
            }
        }
        Ok(Self { sprites, glyphs })
    }
}
fn scene_scale(p: &Pixmap) -> f32 {
    p.height() as f32 / HEIGHT as f32
}
fn scene_transform(p: &Pixmap) -> Transform {
    let s = scene_scale(p);
    Transform::from_scale(s, s)
}
type Rgb = [u8; 3];
fn paint(rgb: Rgb, alpha: u8) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color_rgba8(rgb[0], rgb[1], rgb[2], alpha);
    p
}
fn rect(p: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, c: Rgb, a: u8) {
    if let Some(r) = Rect::from_xywh(x, y, w, h) {
        p.fill_rect(r, &paint(c, a), scene_transform(p), None)
    }
}
fn disk(p: &mut Pixmap, x: f32, y: f32, r: f32, c: Rgb, a: u8) {
    if let Some(path) = PathBuilder::from_circle(x, y, r) {
        p.fill_path(
            &path,
            &paint(c, a),
            FillRule::Winding,
            scene_transform(p),
            None,
        )
    }
}
fn line(p: &mut Pixmap, a: (f32, f32), b: (f32, f32), width: f32, c: Rgb) {
    let mut path = PathBuilder::new();
    path.move_to(a.0, a.1);
    path.line_to(b.0, b.1);
    if let Some(path) = path.finish() {
        p.stroke_path(
            &path,
            &paint(c, 255),
            &Stroke {
                width,
                line_cap: LineCap::Round,
                ..Default::default()
            },
            scene_transform(p),
            None,
        )
    }
}
// Taper each section around its bone, with rounded joints and an inset lit face.
fn scaled(point: Point, factor: f32) -> Point {
    Point::from_xy(point.x * factor, point.y * factor)
}
fn arm_segment(p: &mut Pixmap, start: Point, end: Point, r0: f32, r1: f32, color: Rgb) {
    let axis = end - start;
    let normal = scaled(
        Point::from_xy(-axis.y, axis.x),
        1. / axis.length().max(0.01),
    );
    let mut path = PathBuilder::new();
    for (i, pt) in [
        start + scaled(normal, r0),
        end + scaled(normal, r1),
        end - scaled(normal, r1),
        start - scaled(normal, r0),
    ]
    .into_iter()
    .enumerate()
    {
        if i == 0 {
            path.move_to(pt.x, pt.y);
        } else {
            path.line_to(pt.x, pt.y);
        }
    }
    path.close();
    if let Some(path) = path.finish() {
        p.fill_path(
            &path,
            &paint(color, 255),
            FillRule::Winding,
            scene_transform(p),
            None,
        );
    }
    disk(p, start.x, start.y, r0, color, 255);
    disk(p, end.x, end.y, r1, color, 255);
}

fn draw_arm(
    p: &mut Pixmap,
    shoulder: Point,
    wrist: Point,
    side: f32,
    scale: f32,
    theme: &str,
    foreground: bool,
) {
    let reach = wrist - shoulder;
    let bend = (reach.length() * 0.27).min(27. * scale);
    let outward = scaled(
        Point::from_xy(reach.y, -reach.x),
        side * bend / reach.length().max(1.),
    );
    let mut elbow = shoulder + scaled(reach, 0.51) + outward;
    // Bend over the rear lip so the two visible sections meet even on a deep reach.
    elbow.y = elbow.y.min(158. - 2. * scale);
    let forearm = wrist - elbow;
    let cuff = elbow + scaled(forearm, 0.22);
    let (outline, skin, light, glove, seam) = match theme {
        "chamber-chibi" => (
            [50, 42, 50],
            [199, 186, 182],
            [249, 244, 230],
            [207, 150, 109],
            [252, 209, 108],
        ),
        "omen-chibi" => (
            [23, 21, 37],
            [58, 54, 79],
            [95, 85, 118],
            [54, 49, 76],
            [142, 144, 183],
        ),
        "jett-chibi" => (
            [21, 42, 52],
            [221, 157, 132],
            [255, 207, 179],
            [39, 108, 133],
            [143, 227, 232],
        ),
        _ => (
            [46, 24, 48],
            [173, 103, 88],
            [224, 154, 124],
            [66, 40, 82],
            [182, 116, 193],
        ),
    };
    let armored = theme == "omen-chibi";
    let (upper, joint, bracer, hand) = if armored {
        (15., 10.5, 12., 6.8)
    } else {
        (9., 6.8, 7.5, 5.3)
    };
    let (a, b, r0, r1) = if foreground {
        (elbow, wrist, joint, hand - 0.5)
    } else {
        (shoulder, elbow, upper, joint)
    };
    arm_segment(p, a, b, r0 * scale, r1 * scale, outline);
    arm_segment(p, a, b, (r0 - 1.1) * scale, (r1 - 1.) * scale, skin);
    let lit = scaled(Point::from_xy(-1., -2.), scale);
    if foreground {
        arm_segment(p, cuff, wrist, bracer * scale, hand * scale, outline);
        arm_segment(
            p,
            cuff,
            wrist,
            (bracer - 1.2) * scale,
            (hand - 1.) * scale,
            glove,
        );
        arm_segment(
            p,
            cuff + lit,
            elbow + scaled(forearm, 0.70) + lit,
            2.1 * scale,
            0.7 * scale,
            seam,
        );
    } else {
        arm_segment(
            p,
            shoulder + lit,
            elbow + lit,
            4.4 * scale,
            2.8 * scale,
            light,
        );
    }
    if armored {
        // Slanted lamellae follow each bone as the elbow bends.
        let bands = [
            (shoulder, elbow - shoulder, 0.35, 12.8),
            (shoulder, elbow - shoulder, 0.58, 11.8),
            (elbow, forearm, 0.34, 10.4),
            (elbow, forearm, 0.55, 9.0),
            (elbow, forearm, 0.75, 7.8),
        ];
        for &(start, bone, t, radius) in if foreground { &bands[2..] } else { &bands[..2] } {
            let tangent = scaled(bone, 1. / bone.length().max(1.));
            let normal = Point::from_xy(-tangent.y, tangent.x);
            let center = start + scaled(bone, t);
            let edge = scaled(normal, radius * scale) + scaled(tangent, side * 3. * scale);
            let a = center - edge;
            let b = center + edge;
            let rim = scaled(tangent, 2.4 * scale);
            line(p, (a.x, a.y), (b.x, b.y), 4. * scale, outline);
            line(
                p,
                (a.x + rim.x, a.y + rim.y),
                (b.x + rim.x, b.y + rim.y),
                2.4 * scale,
                light,
            );
        }
    }
}

fn blit(p: &mut Pixmap, img: &Pixmap, x: f32, y: f32, w: f32, h: f32) {
    let scale = scene_scale(p);
    let (x, y, w, h) = (x * scale, y * scale, w * scale, h * scale);
    if w == img.width() as f32 && h == img.height() as f32 {
        p.draw_pixmap(
            x.round() as i32,
            y.round() as i32,
            img.as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            None,
        );
        return;
    }
    let t = Transform::from_row(
        w / img.width() as f32,
        0.,
        0.,
        h / img.height() as f32,
        x,
        y,
    );
    p.draw_pixmap(
        0,
        0,
        img.as_ref(),
        &PixmapPaint {
            quality: FilterQuality::Bilinear,
            ..Default::default()
        },
        t,
        None,
    )
}
fn label(p: &mut Pixmap, a: &Art, s: &str, x: f32, y: f32, scale: f32) {
    if let Some(g) = a.glyphs.get(s) {
        let w = g.width() as f32 * scale * 24. / g.height() as f32;
        blit(p, g, x - w / 2., y - 12. * scale, w, 24. * scale)
    }
}
fn number(p: &mut Pixmap, a: &Art, n: usize, x: f32, y: f32, scale: f32) {
    for (i, c) in n.min(999).to_string().chars().enumerate() {
        label(p, a, &c.to_string(), x + i as f32 * 8. * scale, y, scale)
    }
}
fn keys(layout: &str) -> Vec<Key> {
    let mut keys: Vec<Key> =
        serde_json::from_slice(include_bytes!("../../../assets/ansi.json")).unwrap();
    if layout == "gaming" {
        // Crop four physical ANSI rows at the right edge of F. Keep each
        // row's native stagger and shorten just the spacebar at the cut.
        const IDS: &[u16] = &[
            15, 16, 17, 18, 19, 58, 30, 31, 32, 33, 42, 44, 45, 46, 29, 347, 56, 57,
        ];
        keys.retain(|k| IDS.contains(&k.id));
        for k in &mut keys {
            if k.id == 57 {
                k.w = 5.75 - k.x;
            }
            k.x = (5. + k.x * 48.) / 25.;
            k.w *= 48. / 25.;
            k.y = ((k.y - 2.23) * 34.) / 22.;
            k.h = 34. / 22.;
        }
        return keys;
    } else if layout == "tkl" {
        keys.retain(|k| k.x < 18.3)
    } else if layout == "65" {
        keys.retain_mut(|k| {
            if k.y == 0. {
                if k.id == 1 {
                    k.y = 1.23;
                    return true;
                }
                return false;
            }
            if k.id == 0x29 {
                return false;
            }
            if k.x >= 15. {
                match k.id {
                    0x147 | 0x149 | 0x151 | 0x14f => {
                        k.x = 15.;
                        k.y = match k.id {
                            0x147 => 1.23,
                            0x149 => 2.23,
                            0x151 => 3.23,
                            _ => 4.23,
                        };
                    }
                    0x148 => {
                        k.x = 14.;
                        k.y = 4.23
                    }
                    0x14b | 0x150 | 0x14d => {
                        k.x = match k.id {
                            0x14b => 13.,
                            0x150 => 14.,
                            _ => 15.,
                        };
                    }
                    _ => return false,
                }
            } else if k.id == 0x36 {
                k.w = 1.75
            } else if k.id == 0x15d || k.id == 0x11d {
                return false;
            } else if k.id == 0x15c {
                k.w = 1.
            }
            true
        });
        for k in &mut keys {
            k.y -= 1.23;
        }
    }
    keys
}
fn geometry(layout: &str) -> &'static [Key] {
    static LAYOUTS: std::sync::LazyLock<HashMap<&str, Vec<Key>>> = std::sync::LazyLock::new(|| {
        ["gaming", "full", "tkl", "65"]
            .into_iter()
            .map(|l| (l, keys(l)))
            .collect()
    });
    LAYOUTS.get(layout).unwrap_or(&LAYOUTS["full"])
}
pub fn slot_at(layout: &str, x: f32, y: f32) -> Option<u16> {
    geometry(layout)
        .iter()
        .find(|k| {
            let (left, top) = key_pos(k);
            x >= left && y >= top && x < left + k.w * 25. - 2. && y < top + k.h * 22. - 2.
        })
        .map(|k| k.id)
}
fn bound(c: &Config, layout: &str, slot: u16) -> u16 {
    c.bindings
        .get(layout)
        .and_then(|m| m.get(&slot))
        .copied()
        .unwrap_or(slot)
}
fn assign(c: &mut Config, layout: &str, slot: u16, code: u16) {
    let old = bound(c, layout, slot);
    let swap = geometry(layout)
        .iter()
        .find(|k| k.id != slot && bound(c, layout, k.id) == code)
        .map(|k| k.id);
    let mapping = c.bindings.entry(layout.to_owned()).or_default();
    if let Some(other) = swap {
        mapping.insert(other, old);
    }
    mapping.insert(slot, code);
    mapping.retain(|k, v| k != v);
}
pub fn scan_code(vkey: u32, scan: u32) -> Option<u16> {
    if vkey == 0x13 {
        return Some(0x245);
    }
    if vkey == 0x2c {
        return Some(0x137);
    }
    if vkey == 0x90 {
        return Some(0x45);
    }
    let low = scan as u16 & 255;
    if low == 0 || low == 255 {
        return None;
    }
    Some(low | if scan & 0xff00 != 0 { 0x100 } else { 0 })
}
fn key_legend(id: u16) -> String {
    if let Some(k) = geometry("full").iter().find(|k| k.id == id) {
        return k.label.clone();
    }
    let mut buf = [0u16; 64];
    let len = unsafe {
        windows_sys::Win32::UI::Input::KeyboardAndMouse::GetKeyNameTextW(
            (id as i32) << 16,
            buf.as_mut_ptr(),
            buf.len() as i32,
        )
    };
    let name = String::from_utf16_lossy(&buf[..len.max(0) as usize]).to_ascii_uppercase();
    if !name.is_empty() && name.is_ascii() {
        name
    } else {
        format!("SC{id:X}")
    }
}
fn key_pos(k: &Key) -> (f32, f32) {
    (16. + k.x * 25., 171. + k.y * 22.)
}
fn cap(p: &mut Pixmap, a: &Art, k: &Key, c: &Config, level: f32) {
    let (x, y) = key_pos(k);
    let w = k.w * 25. - 2.;
    let h = k.h * 22. - 2.;
    let d = if level >= 1. { 2. } else { 0. };
    let skin = if c.callouts && ["W", "A", "S", "D"].contains(&k.label.as_str()) {
        "movement"
    } else if c.callouts && c.ability_keys.contains(&k.label) {
        "ability"
    } else {
        "standard"
    };
    let compact = c.layout == "gaming";
    let surface = match (compact, skin) {
        (true, "movement") => "compact_porcelain",
        (true, "ability") => "compact_plum",
        (true, _) => "compact_graphite",
        _ => skin,
    };
    blit(p, &a.sprites[surface], x, y, w, h);
    if level > 0. {
        let img = &a.sprites[if compact { "compact_lit" } else { "pressed" }];
        let tf = Transform::from_row(
            w / img.width() as f32,
            0.,
            0.,
            h / img.height() as f32,
            x,
            y,
        );
        p.draw_pixmap(
            0,
            0,
            img.as_ref(),
            &PixmapPaint {
                opacity: level,
                quality: FilterQuality::Bilinear,
                ..Default::default()
            },
            tf.post_concat(scene_transform(p)),
            None,
        );
    }
    if compact && skin == "ability" {
        rect(
            p,
            x + w - 11.,
            y + h - 9. + d,
            5.,
            1.5,
            accent(&c.theme, [219, 165, 230], [155, 243, 250]),
            220,
        );
    }
    if c.show_labels {
        let legend = if compact && (skin == "movement" || level > 0.53) {
            format!("ink_{}", k.legend)
        } else {
            k.legend.clone()
        };
        label(
            p,
            a,
            &legend,
            if compact && k.legend.len() == 1 {
                x + 13.
            } else {
                x + w / 2.
            },
            y + h / 2. + d - 1.,
            a.glyphs.get(&k.legend).map_or(1., |g| {
                let scale = if compact { 1.35f32 } else { 0.96 };
                scale.min((w - 5.) * g.height() as f32 / (24. * g.width() as f32))
            }),
        )
    }
}
fn accent(theme: &str, reyna: Rgb, jett: Rgb) -> Rgb {
    match theme {
        "chamber-chibi" => [255, 205, 115],
        "omen-chibi" => [123, 199, 255],
        "jett-chibi" => jett,
        _ => reyna,
    }
}
fn rgb(c: &Config, t: f32, pos: f32, impulse: f32) -> Rgb {
    let phase = t * c.speed.clamp(0., 8.) + pos;
    let mut col = match c.rgb.as_str() {
        "rainbow" => [0., 2.094, 4.189].map(|d| 127. + 127. * (phase + d).sin()),
        "static" => {
            let n = u32::from_str_radix(c.color.trim_start_matches('#'), 16).unwrap_or(0xad66ff);
            [
                (n >> 16 & 255) as f32,
                (n >> 8 & 255) as f32,
                (n & 255) as f32,
            ]
        }
        "reactive" if matches!(c.theme.as_str(), "chamber-chibi" | "omen-chibi") => {
            accent(&c.theme, [0; 3], [0; 3]).map(|v| v as f32 * (0.48 + impulse * 0.52))
        }
        "reactive" if c.theme == "jett-chibi" => [
            32. + 94. * impulse,
            112. + 130. * impulse,
            155. + 100. * impulse,
        ],
        "reactive" => [
            80. + 140. * impulse,
            35. + 155. * impulse,
            125. + 125. * impulse,
        ],
        _ if c.theme == "chamber-chibi" => [238., 172. + 26. * phase.sin(), 76.],
        _ if c.theme == "omen-chibi" => [118. + 40. * phase.sin(), 143. + 42. * phase.cos(), 225.],
        _ if c.theme == "jett-chibi" => [64. + 24. * phase.sin(), 192. + 36. * phase.cos(), 234.],
        _ => [171. + 62. * phase.sin(), 57. + 23. * phase.cos(), 233.],
    };
    for v in &mut col {
        *v *= c.brightness.min(100) as f32 / 100.;
    }
    col.map(|v| v as u8)
}
pub struct Renderer {
    root: PathBuf,
    theme: String,
    art: Art,
    retry_theme: Option<(String, Instant)>,
    layout: Vec<Key>,
    last_config: Option<Config>,
    last_cursor: [f32; 2],
    output_width: Option<u32>,
    cache_key: String,
    pending: Option<(String, u16)>,
    base: Pixmap,
    pub frame: Pixmap,
    start: Instant,
    last: Instant,
    left: (f32, f32),
    history: [usize; 16],
    sample: Instant,
}
impl Renderer {
    pub fn new(root: PathBuf, c: &Config) -> Result<Self, String> {
        let (art, theme) = match Art::load(&root, &c.theme) {
            Ok(a) => (a, c.theme.clone()),
            Err(_) => (
                Art::load(&root, "reyna-chibi")?,
                String::from("reyna-chibi"),
            ),
        };
        let now = Instant::now();
        Ok(Self {
            root,
            theme,
            art,
            retry_theme: None,
            layout: vec![],
            last_config: None,
            last_cursor: [0.; 2],
            output_width: None,
            cache_key: String::new(),
            pending: None,
            base: Pixmap::new(800, HEIGHT).unwrap(),
            frame: Pixmap::new(800, HEIGHT).unwrap(),
            start: now,
            last: now,
            left: (Self::width(c) as f32 - 277., 170.),
            history: [0; 16],
            sample: now,
        })
    }
    pub fn select_slot(&mut self, layout: &str, x: f32, y: f32) {
        self.pending = slot_at(layout, x, y).map(|slot| (layout.to_owned(), slot));
        self.last_config = None;
    }
    pub fn is_binding(&self) -> bool {
        self.pending.is_some()
    }
    pub fn cancel_binding(&mut self) {
        if self.pending.take().is_some() {
            self.last_config = None;
        }
    }
    pub fn commit_binding(
        &mut self,
        settings: &mut crate::Settings,
        layout: &str,
        code: u16,
    ) -> std::io::Result<bool> {
        let Some((selected, slot)) = self.pending.take() else {
            return Ok(false);
        };
        self.last_config = None;
        if selected != layout {
            return Ok(false);
        }
        settings.reload();
        let previous = settings.value.bindings.clone();
        assign(&mut settings.value, layout, slot, code);
        if let Err(err) = settings.save() {
            settings.value.bindings = previous;
            return Err(err);
        }
        Ok(true)
    }
    pub fn set_output_width(&mut self, width: u32) {
        if self.output_width != Some(width) {
            self.output_width = Some(width);
            self.cache_key.clear();
            self.last_config = None;
        }
    }
    pub fn placement_controls(&mut self) {
        let p = &mut self.frame;
        blit(p, &self.art.sprites["counter"], 8., 84., 218., 30.);
        label(p, &self.art, "Drag desk to move", 66., 99., 0.98);
        rect(p, 124., 90., 1., 18., [142, 116, 164], 255);
        label(p, &self.art, "Lock position", 175., 99., 1.);
        if self.pending.is_none() {
            blit(p, &self.art.sprites["counter"], 8., 55., 155., 25.);
            label(p, &self.art, "Click a key to rebind", 85., 68., 0.98);
        }
        for i in 0..3 {
            let w = p.width() as f32 / scene_scale(p);
            line(
                p,
                (w - 9. - 4. * i as f32, 317.),
                (w - 5., 313. - 4. * i as f32),
                1.5,
                [229, 206, 244],
            );
        }
    }
    pub fn lock_hit(x: f32, y: f32) -> bool {
        (124.0..226.0).contains(&x) && (84.0..114.0).contains(&y)
    }
    pub fn width(c: &Config) -> u32 {
        match c.layout.as_str() {
            "gaming" => 512,
            "tkl" => 690,
            "65" => 636,
            _ => 800,
        }
    }
    pub fn draw(&mut self, c: &Config, s: &mut Input, cursor: [f32; 2]) -> bool {
        let now = Instant::now();
        let active = s
            .changed
            .into_iter()
            .chain(s.wheel.map(|v| v.1))
            .any(|at| now.saturating_duration_since(at).as_secs_f32() < 1.15)
            || (c.mouse_mode == "absolute" && self.last_cursor != cursor);
        if self
            .pending
            .as_ref()
            .is_some_and(|(layout, _)| layout != &c.layout)
        {
            self.cancel_binding();
        }
        let changed = self.last_config.as_ref() != Some(c);
        if !active && !changed && now.duration_since(self.last).as_millis() < 83 {
            return false;
        }
        if changed {
            self.last_config = Some(c.clone());
        }
        self.last_cursor = cursor;
        if c.theme != self.theme
            && self
                .retry_theme
                .as_ref()
                .is_none_or(|(name, t)| name != &c.theme || t.elapsed().as_secs() >= 2)
        {
            if let Ok(a) = Art::load(&self.root, &c.theme) {
                self.art = a;
                self.cache_key.clear();
                self.theme = c.theme.clone();
                self.retry_theme = None;
            } else {
                self.retry_theme = Some((c.theme.clone(), Instant::now()));
            }
        }
        let now = Instant::now();
        let t = now.duration_since(self.start).as_secs_f32();
        let dt = now.duration_since(self.last).as_secs_f32();
        self.last = now;
        let width = Self::width(c);
        let w = width as f32;
        let mouse_x = w - 100.;
        let cache = format!(
            "{}:{}:{}:{:?}:{:?}",
            c.layout,
            c.show_labels,
            c.callouts,
            c.ability_keys,
            c.bindings.get(&c.layout)
        );
        if self.cache_key != cache {
            self.layout = geometry(&c.layout).to_vec();
            for k in &mut self.layout {
                k.bound = bound(c, &c.layout, k.id);
                k.legend = key_legend(k.bound);
            }
            let pixels = self.output_width.unwrap_or(width).clamp(260, 2400);
            let height = pixels * HEIGHT / width;
            self.base = Pixmap::new(pixels, height).unwrap();
            blit(
                &mut self.base,
                &self.art.sprites["desk_base"],
                0.,
                158.,
                w,
                164.,
            );
            blit(
                &mut self.base,
                &self.art.sprites["mousepad"],
                w - 200.,
                169.,
                189.,
                139.,
            );
            if c.layout == "gaming" {
                blit(
                    &mut self.base,
                    &self.art.sprites["compact_plate"],
                    13.,
                    166.,
                    290.,
                    146.,
                );
            }
            for k in &self.layout {
                cap(&mut self.base, &self.art, k, c, 0.)
            }
            self.frame = Pixmap::new(pixels, height).unwrap();
            self.cache_key = cache;
        }
        let a = &self.art;
        let p = &mut self.frame;
        p.fill(Color::TRANSPARENT);
        let rates = s.rates(now, c.peak_reset_seconds);
        let total = rates[0] + rates[1];
        let empress = c.empress && total >= c.threshold.max(1);
        let age = |v: Option<Instant>| {
            v.map_or(10000., |t| now.saturating_duration_since(t).as_secs_f32())
        };
        let mouse_decay = (-9. * age(s.moved)).exp();
        let delta = if c.mouse_mode == "absolute" {
            [cursor[0] * 2. - 1., cursor[1] * 2. - 1.]
        } else {
            [
                s.motion[0] * mouse_decay * c.sensitivity / 60.,
                s.motion[1] * mouse_decay * c.sensitivity / 45.,
            ]
        };
        let mx = mouse_x + delta[0].clamp(-1., 1.) * 62.;
        let my = 238. + delta[1].clamp(-1., 1.) * 38.;
        let mut target = (w - 277., 170.);
        let mut newest = None;
        let mut movement = (0., 0., 0);
        let mut orb = 0f32;
        let mut impact = (mx, age(s.last_button.iter().copied().flatten().max()));
        for k in &self.layout {
            let (x, y) = key_pos(k);
            let center = (x + k.w * 12.5, y + 7.);
            if let Some(&pressed) = s.held.get(&k.bound) {
                if newest.is_none_or(|time| pressed > time) {
                    target = center;
                    newest = Some(pressed)
                }
                if ["W", "A", "S", "D"].contains(&k.label.as_str()) {
                    movement.0 += center.0;
                    movement.1 += center.1;
                    movement.2 += 1;
                }
            }
            if let Some((id, at)) = s.last_key {
                if id == k.bound {
                    let elapsed = age(Some(at));
                    if elapsed < impact.1 {
                        impact = (center.0, elapsed)
                    }
                    if newest.is_none() && elapsed < 0.25 {
                        target = center;
                    }
                }
            }
            if c.ability_keys.contains(&k.label) {
                let elapsed = age(s.pressed.get(&k.bound).copied());
                orb = orb.max((1. - elapsed / 0.32).max(0.));
            }
        }
        if movement.2 > 0 {
            target = (
                movement.0 / movement.2 as f32,
                movement.1 / movement.2 as f32,
            )
        }
        let spring = 1. - (-22. * dt).exp();
        self.left.0 += (target.0 - self.left.0) * spring;
        self.left.1 += (target.1 - self.left.1) * spring;
        let ripple = |x: f32| {
            let d = (x - impact.0).abs();
            ((1. - (d - impact.1 * 700.).abs() / 130.).max(0.) * (1. - impact.1).max(0.)).min(1.)
        };
        let left = (
            self.left.0,
            self.left.1 + (1. - age(s.last_key.map(|v| v.1)) / 0.10).max(0.) * 4.,
        );
        let cx = ((left.0 + mx) * 0.5 + 9.).clamp(w * 0.38, w - 96.);
        let fitted_head = matches!(
            self.theme.as_str(),
            "jett-chibi" | "omen-chibi" | "chamber-chibi"
        );
        let (dx, dy, hand_w, hand_h) = if c.layout == "gaming" {
            (4., -23., 29., 28.)
        } else {
            (-20., -26., 39., 38.)
        };
        let bob = (t * 2.4).sin() * 1.7;
        let scale = c.character_scale.clamp(0.55, 1.45);
        let cy = 162. + bob;
        if empress {
            blit(
                p,
                &a.sprites["aura"],
                cx - 91. * scale,
                (cy - 166. * scale).max(-10.),
                182. * scale,
                172. * scale,
            );
        }
        let pressed = |i: usize| s.buttons[i] || age(s.last_button[i]) < 0.085;
        let thumb = if pressed(3) {
            -2.
        } else if pressed(4) {
            2.
        } else {
            0.
        };
        let left_wrist = Point::from_xy(left.0 + dx + hand_w * 0.79, left.1 + dy + hand_h * 0.10);
        let right_wrist = Point::from_xy(mx - 19. + thumb + 13., my - 26.);
        let arms = |p: &mut Pixmap, foreground| {
            for (side, wrist) in [(-1., left_wrist), (1., right_wrist)] {
                draw_arm(
                    p,
                    Point::from_xy(cx + side * 34. * scale, cy - 45. * scale),
                    wrist,
                    side,
                    scale,
                    &self.theme,
                    foreground,
                );
            }
        };
        arms(p, false);
        blit(
            p,
            &a.sprites["reyna_body"],
            cx - 48. * scale,
            cy - 67. * scale,
            96. * scale,
            79. * scale,
        );
        let focus = age(s.last_key.map(|v| v.1))
            .min(age(s.moved))
            .min(age(s.last_button[0]))
            < 0.35;
        let head = if empress {
            "reyna_head_empress"
        } else if t % 4.3 > 4.14 {
            "reyna_head_blink"
        } else if focus {
            "reyna_head_focus"
        } else {
            "reyna_head_idle"
        };
        let head_img = &a.sprites[head];
        let head_h = if fitted_head { 125. } else { 119. } * scale;
        let head_w = if fitted_head {
            head_h * head_img.width() as f32 / head_img.height() as f32
        } else {
            123. * scale
        };
        let head_y = (cy - if fitted_head { 158. } else { 151. } * scale).max(1.);
        let angle = delta[0].clamp(-1., 1.) * 6.;
        if angle.abs() < 0.35 {
            blit(p, head_img, cx - head_w / 2., head_y, head_w, head_h);
        } else {
            let transform = Transform::from_row(
                head_w / head_img.width() as f32,
                0.,
                0.,
                head_h / head_img.height() as f32,
                cx - head_w / 2.,
                head_y,
            )
            .post_rotate_at(angle, cx, head_y + head_h * 0.80);
            p.draw_pixmap(
                0,
                0,
                head_img.as_ref(),
                &PixmapPaint {
                    quality: FilterQuality::Bilinear,
                    ..Default::default()
                },
                transform.post_concat(scene_transform(p)),
                None,
            );
        }
        // Composite the complete desk silhouette over the character, including
        // its rear lip and the mousepad. The mouse and input feedback sit on top.
        p.draw_pixmap(
            0,
            0,
            self.base.as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            None,
        );
        for k in &self.layout {
            let recent = s.released.get(&k.bound).copied();
            let level = if s.held.contains_key(&k.bound) {
                1.
            } else {
                (1. - age(recent) / 0.12).clamp(0., 0.99)
            };
            if level > 0. {
                cap(p, a, k, c, level)
            }
        }
        // Sample one continuous lighting gradient for all three desk zones.
        let stops = (0..=24)
            .map(|i| {
                let u = i as f32 / 24.;
                let x = u * w;
                let [r, g, b] = rgb(c, t, x / 120., ripple(x));
                GradientStop::new(u, Color::from_rgba8(r, g, b, 255))
            })
            .collect();
        if let Some(shader) = LinearGradient::new(
            Point::from_xy(0., 0.),
            Point::from_xy(w, 0.),
            stops,
            SpreadMode::Pad,
            Transform::identity(),
        ) {
            let strip = |p: &mut Pixmap, x, y, width, height, alpha| {
                let mut brush = Paint {
                    shader: shader.clone(),
                    ..Default::default()
                };
                brush.shader.apply_opacity(alpha);
                if let Some(r) = Rect::from_xywh(x, y, width, height) {
                    p.fill_rect(r, &brush, scene_transform(p), None)
                }
            };
            let glow = c.glow_radius.clamp(0., 12.);
            strip(p, 8., 314., w - 16., 2., 1.);
            strip(p, 8., 313. - glow / 2., w - 16., glow, 0.18);
            strip(p, 12., 308., w - 219., 2., 0.55);
            strip(p, 12., 308. - glow / 2., w - 219., glow, 0.12);
            for y in [172., 304.] {
                strip(p, w - 190., y, 168., 1.5, 0.7);
            }
            for x in [w - 198., w - 14.] {
                strip(p, x, 181., 1.5, 114., 0.7);
            }
        }
        blit(p, &a.sprites["mouse"], mx - 24., my - 28., 48., 65.);
        arms(p, true);
        blit(
            p,
            &a.sprites["reyna_hand_left"],
            left.0 + dx + hand_w,
            left.1 + dy,
            -hand_w,
            hand_h,
        );
        let hand = match (pressed(0), pressed(1)) {
            (true, true) => "reyna_hand_right_both",
            (true, false) => "reyna_hand_right_lmb",
            (false, true) => "reyna_hand_right_rmb",
            _ => "reyna_hand_right",
        };
        blit(p, &a.sprites[hand], mx - 19. + thumb, my - 30., 39., 51.);
        if c.soul_orb && orb > 0. {
            for (r, alpha) in [(13., 40), (8., 115), (4., 245)] {
                disk(
                    p,
                    left.0 + 18.,
                    left.1 - 19.,
                    r * orb,
                    accent(&c.theme, [225, 116, 255], [126, 228, 252]),
                    alpha,
                )
            }
        }
        for (i, x) in [(0, -8.), (1, 8.), (3, -18.), (4, -17.)] {
            if pressed(i) {
                disk(
                    p,
                    mx + x,
                    my + if i == 4 { 3. } else { 13. },
                    3.,
                    accent(&c.theme, [255, 115, 250], [128, 241, 255]),
                    230,
                )
            }
        }
        if pressed(2) {
            rect(p, mx - 2., my + 21., 4., 7., [104, 255, 239], 245)
        }
        if let Some((direction, at)) = s.wheel {
            if age(Some(at)) < 0.22 {
                label(
                    p,
                    a,
                    if direction > 0 { "↑" } else { "↓" },
                    mx,
                    my - 32.,
                    1.2,
                )
            }
        }
        if self.sample.elapsed().as_secs_f32() >= 0.125 {
            self.history.rotate_left(1);
            self.history[15] = total;
            self.sample = now;
        }
        if c.show_cps || c.show_kps {
            let hud_width = if c.show_cps {
                if c.show_kps {
                    272.
                } else {
                    222.
                }
            } else {
                60.
            };
            let hud_scale = ((cx - head_w * 0.5 - 17.) / hud_width).clamp(0.56, 1.);
            let hud_x = |x: f32| 9. + (x - 9.) * hud_scale;
            let hud_y = |y: f32| 68. + (y - 124.) * hud_scale;
            blit(
                p,
                &a.sprites["counter"],
                9.,
                hud_y(124.),
                hud_width * hud_scale,
                29. * hud_scale,
            );
            let mut x = 18.;
            if c.show_cps {
                label(p, a, "CPS", hud_x(x + 12.), hud_y(138.), 1. * hud_scale);
                number(p, a, total, hud_x(x + 34.), hud_y(138.), 1.35 * hud_scale);
                for (offset, text, n) in [
                    (65., "L", rates[0]),
                    (92., "R", rates[1]),
                    (133., "PEAK", s.peak),
                ] {
                    label(p, a, text, hud_x(x + offset), hud_y(138.), 0.78 * hud_scale);
                    number(
                        p,
                        a,
                        n,
                        hud_x(x + offset + if text == "PEAK" { 22. } else { 11. }),
                        hud_y(138.),
                        0.8 * hud_scale,
                    )
                }
                for (i, &v) in self.history.iter().enumerate() {
                    let h = (v as f32 * 1.3).clamp(1., 16.);
                    rect(
                        p,
                        hud_x(x + 170. + i as f32 * 2.),
                        hud_y(147. - h),
                        1.5 * hud_scale,
                        h * hud_scale,
                        accent(&c.theme, [197, 130, 255], [98, 227, 244]),
                        230,
                    )
                }
                x += 210.;
            }
            if c.show_kps {
                label(p, a, "KPS", hud_x(x + 12.), hud_y(138.), 0.9 * hud_scale);
                number(p, a, rates[2], hud_x(x + 33.), hud_y(138.), 1. * hud_scale)
            }
        }
        if let Some((_, slot)) = &self.pending {
            if let Some(k) = self.layout.iter().find(|k| k.id == *slot) {
                let (x, y) = key_pos(k);
                let width = k.w * 25. - 2.;
                let height = k.h * 22. - 2.;
                for (dx, dy, w, h) in [
                    (0., 0., width, 2.),
                    (0., height - 2., width, 2.),
                    (0., 0., 2., height),
                    (width - 2., 0., 2., height),
                ] {
                    rect(p, x + dx, y + dy, w, h, [255, 208, 129], 255);
                }
                blit(p, &a.sprites["counter"], 8., 48., 185., 34.);
                label(p, a, "Press a key", 100., 59., 1.05);
                label(p, a, "Click outside to cancel", 100., 72., 0.78);
            }
        }
        true
    }
}
pub fn cursor() -> [f32; 2] {
    use windows_sys::Win32::{Foundation::POINT, UI::WindowsAndMessaging::*};
    unsafe {
        let mut pt = POINT::default();
        GetCursorPos(&mut pt);
        [
            (pt.x - GetSystemMetrics(SM_XVIRTUALSCREEN)) as f32
                / GetSystemMetrics(SM_CXVIRTUALSCREEN).max(1) as f32,
            (pt.y - GetSystemMetrics(SM_YVIRTUALSCREEN)) as f32
                / GetSystemMetrics(SM_CYVIRTUALSCREEN).max(1) as f32,
        ]
        .map(|v| v.clamp(0., 1.))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn remapping_changes_the_pressed_cap_and_survives_serialization() {
        let mut c = Config::default();
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        let mut r = Renderer::new(root, &c).unwrap();
        r.set_output_width(1024);
        let slot = slot_at("gaming", 155., 182.).unwrap();
        assert_eq!(slot, 17);
        assign(&mut c, "gaming", slot, 36); // W slot now listens to J
        let c: Config = serde_json::from_slice(&serde_json::to_vec(&c).unwrap()).unwrap();
        let mut keys = Input::default();
        r.draw(&c, &mut keys, [0.5; 2]);
        assert_eq!(r.frame.width(), 1024);
        assert_eq!(r.frame.height(), 644);
        let sample = |r: &Renderer| r.frame.pixel(322, 390).unwrap();
        let idle = sample(&r);
        keys.key(17, true, Instant::now());
        r.draw(&c, &mut keys, [0.5; 2]);
        assert_eq!(idle, sample(&r));
        keys.key(36, true, Instant::now());
        r.draw(&c, &mut keys, [0.5; 2]);
        assert_ne!(idle, sample(&r));
        assert_eq!(r.layout.iter().find(|k| k.id == slot).unwrap().legend, "J");
        let mut c = c;
        assign(&mut c, "gaming", slot, 30);
        assert_eq!(bound(&c, "gaming", 30), 36);
        assert_eq!(bound(&c, "full", 30), 30);
    }
    #[test]
    fn desk_hides_waist_but_hands_reach_over_it_for_every_agent() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        for theme in ["reyna-chibi", "jett-chibi", "chamber-chibi", "omen-chibi"] {
            let mut config = Config {
                theme: theme.into(),
                ..Config::default()
            };
            let mut renderer = Renderer::new(root.clone(), &config).unwrap();
            for layout in ["gaming", "full", "tkl", "65"] {
                config.layout = layout.into();
                let mut input = Input::default();
                renderer.left = (Renderer::width(&config) as f32 - 277., 170.);
                renderer.draw(&config, &mut input, [0.5; 2]);
                let width = renderer.frame.width();
                let mx = width as f32 - 100.;
                let cx = ((renderer.left.0 + mx) * 0.5 + 9.)
                    .clamp(width as f32 * 0.38, width as f32 - 96.) as u32;
                // The waist must disappear behind the desk between the two elbows.
                for y in 158..171 {
                    for x in cx - 6..cx + 6 {
                        let surface = renderer.base.pixel(x, y).unwrap();
                        if surface.alpha() == 255 {
                            assert_eq!(
                                renderer.frame.pixel(x, y),
                                Some(surface),
                                "{theme} {layout} ({x},{y})"
                            );
                        }
                    }
                }
                let glove_pixels = |x: u32, y: u32, w: u32, h: u32| {
                    (y..y + h)
                        .flat_map(|y| (x..x + w).map(move |x| (x, y)))
                        .filter(|&(x, y)| renderer.frame.pixel(x, y) != renderer.base.pixel(x, y))
                        .count()
                };
                let left_x = (renderer.left.0 + if layout == "gaming" { 4. } else { -20. }) as u32;
                assert!(
                    glove_pixels(left_x, 163, 29, 8) > 8,
                    "{theme} {layout} keyboard hand"
                );
                // A clicked index finger visibly changes the pose atop the mouse.
                let finger = |r: &Renderer| {
                    (210..245)
                        .flat_map(|y| {
                            ((mx as u32 - 19)..(mx as u32 + 20)).map(move |x| r.frame.pixel(x, y))
                        })
                        .collect::<Vec<_>>()
                };
                let idle = finger(&renderer);
                input.button(0, true, Instant::now());
                renderer.draw(&config, &mut input, [0.5; 2]);
                assert_ne!(idle, finger(&renderer), "{theme} {layout} mouse hand");
            }
        }
    }

    #[test]
    fn physical_layouts_have_unique_scancodes_and_no_overlaps() {
        for (layout, count) in [("gaming", 18), ("full", 104), ("tkl", 87), ("65", 68)] {
            let k = keys(layout);
            if layout != "65" {
                assert_eq!(k.len(), count)
            } else {
                assert!((65..=69).contains(&k.len()))
            }
            for (i, a) in k.iter().enumerate() {
                for b in &k[i + 1..] {
                    assert_ne!(a.id, b.id);
                    assert!(
                        a.x + a.w <= b.x + 0.001
                            || b.x + b.w <= a.x + 0.001
                            || a.y + a.h <= b.y + 0.001
                            || b.y + b.h <= a.y + 0.001,
                        "{layout}: {} overlaps {}",
                        a.label,
                        b.label
                    );
                }
            }
        }
    }
}
