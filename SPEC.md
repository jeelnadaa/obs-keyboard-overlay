# Chibi Reyna Stream & Desktop Overlay — Technical Specification (`SPEC.md`)

## 1. Overview & Goals

A custom, input-reactive **Chibi Reyna** (Valorant-inspired) keyboard & mouse overlay built for both **live streaming in OBS Studio** and **personal gameplay without OBS**.

### Core Design Principles
1. **No Extra App Needed in OBS:** Runs natively inside OBS Studio as a custom **OBS Source Plugin** (`reyna-overlay.dll`)—add it directly in your OBS Sources list with `+ -> Chibi Reyna Overlay`, with no separate window capture or background helper app required.
2. **Ultra-Lightweight Standalone Mode (No OBS):** A tiny native Windows desktop overlay (`reyna-overlay.exe`) that shares the exact same core engine and art assets, running as an always-on-top, click-through transparent window with minimal CPU/RAM overhead.
3. **Anti-Cheat Safe (Valorant / Riot Vanguard Friendly):** Uses strictly read-only Windows input APIs (Raw Input `WM_INPUT` with `RIDEV_INPUTSINK` / passive hook observation). Never injects inputs, never touches game memory, and works cleanly in Borderless Windowed and Fullscreen modes.

---

## 2. Dual-Mode Architecture

Both modes share a single modular codebase (`reyna-core`) so visuals, animations, physics, and `config.json` behave identically everywhere.

```text
                  +--------------------------------------+
                  |             reyna-core               |
                  |  - Global Input Listener (Raw Input) |
                  |  - CPS/KPS & Mouse Delta Engine      |
                  |  - Chibi Reyna Rig & Animation State |
                  |  - RGB Desk & Keycap State Machine   |
                  |  - Shared 2D GPU/Canvas Renderer     |
                  +------------------+-------------------+
                                     |
              +----------------------+----------------------+
              |                                             |
              v                                             v
+---------------------------+                 +---------------------------+
|   OBS Studio Plugin Mode  |                 | Standalone Desktop Mode   |
|   (reyna-overlay.dll)     |                 | (reyna-overlay.exe)       |
| - Native OBS Source       |                 | - Transparent Win32 HWND  |
| - Direct OBS GPU texture  |                 | - Always-on-top +         |
| - Configured in OBS Props |                 |   WS_EX_TRANSPARENT       |
| - Zero external apps      |                 | - Tray icon for drag/cfg  |
+---------------------------+                 +---------------------------+
```

### Recommended Tech Stack
- **Language:** **Rust** (`cargo` + `rustc`, already installed) with `windows-rs` for native Win32 APIs and minimal dependencies.
- **Why Rust + Native Win32/Direct2D (or `wgpu`/`tiny-skia`):**
  - Compiles both a native **Windows `.dll` (`cdylib`)** for OBS Studio (`C:\Program Files\obs-studio\obs-plugins\64bit\`) and a tiny standalone **`.exe`** (`< 5 MB` binary, target `< 20 MB` RAM, `< 1%` CPU, no Electron/Chromium runtime overhead).
  - *Alternative fallback if custom Web/SVG theming is preferred later:* Embedded lightweight WebView2 for standalone + OBS Browser Source, though native rendering is faster, smaller, and avoids needing a separate daemon in OBS.

### Performance Targets
| Metric | Standalone Desktop Mode | Native OBS Plugin Mode |
|---|---|---|
| Memory (RAM) | `< 25 MB` | `< 30 MB` inside OBS process |
| CPU Usage (idle / active) | `< 0.5%` / `< 1.5%` | `< 1.5%` |
| Frame Rate | `60 FPS` (configurable: 30 / 60 / 120) | Synced to OBS canvas FPS |
| Input Latency | `< 8 ms` (event-driven Raw Input) | `< 8 ms` |

---

## 3. Character Design: Chibi Reyna

### Visual Style
- **Theme:** Cute chibi-style **Reyna** (Valorant-inspired violet, magenta, and obsidian palette).
- **Character Details:**
  - Chibi proportions (large expressive head, cute torso above the desk edge, expressive paws/hands).
  - Dark hair with signature purple/magenta streaks and high-contrast anime/chibi shading.
  - Glowing violet eyes with reactive intensity.
  - Optional toggleable **Empress Aura** / **Soul Orb** accents.

### Dual-Hand Rig & Animation System
Instead of static Bongo Cat 2-frame slaps, the rig uses layered modular sprites + procedural inverse kinematics / smooth interpolation:

1. **Left Hand (Keyboard Hand):**
   - Positioned over the full keyboard.
   - Smoothly glides toward the active key cluster (`WASD`, `Q/E/C/X` abilities, `Space`, `Shift/Ctrl`, or typing zones) when keys are pressed, with a crisp key-tap press animation and spring return.
   - Supports multi-key chords (e.g., holding `W+A` + tapping `Space` keeps hand anchored on movement cluster with tap bounce).
2. **Right Hand (Mouse Hand):**
   - Resting naturally on the gaming mouse.
   - Tracks mouse movement dynamically across the mousepad bounds.
   - **Finger Animation:** Independent index finger depression on **Left Click (LMB)** and middle finger depression on **Right Click (RMB)**, plus thumb nudge on **Mouse 4 / Mouse 5** side buttons.
3. **Expressions & Reactive States:**
   - **Idle:** Gentle breathing bob + periodic eye blink.
   - **Active / Combat:** Focused expression; rapid mouse movement tilts head slightly toward cursor direction.
   - **High CPS / Empress Mode:** Above a configurable CPS threshold (e.g. `>= 8 CPS` or rapid ability + kill-key bursts), eyes glow bright magenta/purple with a subtle Empress aura around the chibi.
   - **Ability Flash (`Q`, `E`, `C`, `X`):** Configurable keybinds flash a mini purple Soul Orb glow near her keyboard hand or desk.

### Modular Asset Format & Asset Acquisition (`/assets`)
All character and peripheral art is stored as clean, transparent layered PNGs (or SVG->PNG at startup) so artwork can be swapped or upgraded anytime without rebuilding binaries:
- `desk_base.png`, `mousepad.png`
- `reyna_body.png`, `reyna_head_idle.png`, `reyna_head_blink.png`, `reyna_head_empress.png`
- `reyna_hand_left.png`, `reyna_hand_right.png`, `reyna_hand_right_lmb.png`, `reyna_hand_right_rmb.png`
- Custom skin packs supported via `assets/themes/<theme_name>/`.

**Agent Asset Directive (Generate or Source Online):**
- The implementing agent MUST acquire or generate all required visual assets so the overlay works completely out of the box without manual user art creation.
- **Priority 1 — Check/Source Online (Optional):** Search for suitable, cleanly licensed / free-to-use chibi or peripheral sprite assets online if appropriate matches exist.
- **Priority 2 — Generate Custom Layered Assets (Default / Fallback):** Generate cohesive, high-craft **Chibi Reyna** layered sprites (via image generation / vector illustration + clean background removal / alpha transparency) and crisp procedural/vector peripherals (full keyboard, gaming mouse, RGB desk, Soul Orb/Empress effects) directly into `assets/themes/reyna-chibi/`.
- **Visual Consistency Check:** All generated or sourced layers MUST share a unified chibi art style, consistent lighting/line weight, exact anchor alignment (torso -> head -> hands -> keyboard/mouse), and clean transparent backgrounds (no solid-box artifacts).

---

## 4. Peripherals & Overlay Features

### 4.1 Full Keyboard Keystroke Display
- **Layout:** Full-size **100% ANSI Keyboard** (`Esc`, `F1–F12`, Print/Scroll/Pause, Number row, `QWERTY` alphas, Modifiers, Arrow keys, Nav cluster, and Numpad), with an option in config to switch to **TKL (80%)** or **65%** if a narrower overlay width is desired.
- **Per-Key Live Visuals:**
  - Instant pressed state (keycap visibly depresses `2–3 px` + lights up in Reyna violet/RGB).
  - Subtle fade-out trail (`120 ms`) on release so fast taps remain readable on stream.
  - Optional Valorant keycap callout icons/colors on `W/A/S/D`, `Q/E/C/X`, `Shift`, `Ctrl`, `Space`.

### 4.2 CPS Counter (Clicks Per Second)
- **Metrics Tracked:**
  - **LMB CPS** (sliding 1000 ms window)
  - **RMB CPS** (sliding 1000 ms window)
  - **Combined Total CPS**
  - **Peak CPS** (session max, with auto-reset option)
  - Optional **KPS** (Keyboard Keys Per Second) badge beside CPS.
- **Visual Presentation:** Sleek obsidian-glass pill/badge integrated on the desk corner with neon violet border, live numeric readout, and a mini sparkline/bar that pulses at high CPS.

### 4.3 Mouse with Clicks & Live Movement
- **Mouse Visual:** Top-down/isometric sleek gaming mouse under Reyna's right hand.
- **Tracked Inputs:**
  - **LMB** (Left Click) — glowing highlight + finger tap
  - **RMB** (Right Click) — glowing highlight + finger tap
  - **MMB** (Middle Click) — scroll wheel highlight
  - **Scroll Up / Scroll Down** — animated directional arrow/pulse on wheel
  - **Side Buttons (`M4` / `M5`)** — side button glow
- **Movement Modes (Crucial for FPS games like Valorant):**
  1. **FPS Delta Spring Mode (Default):** Reads raw mouse deltas (`WM_INPUT`) and moves the mouse/arm within the mousepad area, smoothly recentering toward neutral when the physical mouse stops—ideal for FPS games where cursor is locked at screen center.
  2. **Absolute Cursor Mode:** Maps desktop cursor `(x, y)` directly onto mousepad bounds (ideal for desktop/MOBA/menu use).

### 4.4 RGB Desk
- **Visual Zones:**
  - Desk front/top LED edge strip
  - Under-keyboard ambient RGB halo
  - Mousepad perimeter RGB trim
- **Lighting Modes:**
  1. **Reyna Empress (Default):** Deep purple, violet, and magenta breathing wave.
  2. **Rainbow Wave:** Smooth flowing full-spectrum RGB gradient.
  3. **Input Reactive:** Base dim violet glow that pulses bright magenta/cyan ripples outward from the pressed key or mouse click.
  4. **Static Custom:** User-picked hex color.
- **Controls:** Brightness (`0–100%`), animation speed, and glow radius.

---

## 5. User Controls & Configuration

### OBS Studio Mode (`reyna-overlay.dll`)
Configured directly inside OBS **Source Properties**:
- Keyboard Layout (`Full 100%` / `TKL` / `65%`)
- Mouse Mode (`FPS Delta Spring` / `Absolute`) & Mouse Sensitivity
- RGB Mode, Color, Speed, Brightness
- Show/Hide toggles: CPS Counter, KPS Counter, Key Labels, Empress Effect
- Character Scale / Theme selector

### Standalone Desktop Mode (`reyna-overlay.exe`)
- **Click-Through by Default:** Mouse clicks pass right through the overlay to your game (`WS_EX_TRANSPARENT | WS_EX_LAYERED | WS_EX_NOACTIVATE`).
- **System Tray Icon + Hotkey (`Ctrl+Shift+F9`):**
  - Toggle **Edit/Drag Mode** (temporarily unlocks window so you can drag position or resize corner, then re-locks click-through).
  - Switch **RGB Preset** / **Keyboard Layout** / **Opacity** (`30%–100%`).
  - Toggle **Hide in Fullscreen / Show Always**.
  - **Auto-start with Windows** toggle.
- **Shared Config File:** `config.json` stored alongside the shared assets (or `%APPDATA%\ReynaOverlay\config.json`), hot-reloaded on save.

---

## 6. Proposed Workspace Layout (`d:\overlay`)

```text
d:\overlay\
├── SPEC.md
├── Cargo.toml                  # Rust workspace
├── config.default.json         # Default layout, RGB, CPS, & keybind settings
├── assets\
│   ├── themes\
│   │   └── reyna-chibi\        # Layered chibi Reyna + peripherals sprites
│   └── fonts\                  # Clean UI font for keycaps & CPS counter
├── crates\
│   ├── reyna-core\             # Input hook (Raw Input), CPS/KPS, rig state, renderer
│   ├── reyna-desktop\          # Ultra-lightweight standalone transparent Win32 app
│   └── reyna-obs-plugin\       # Native OBS Studio source plugin (.dll)
└── scripts\
    ├── install-obs-plugin.ps1  # Copies built .dll + assets into OBS Studio cleanly
    └── package-release.ps1     # Bundles standalone .exe + OBS plugin zip
```

---

## 7. Implementation Milestones

### Phase 1: Input Engine & Core State (`reyna-core`)
- Global Windows Raw Input (`WM_INPUT` + `RIDEV_INPUTSINK`) message-only window thread for zero-lag, anti-cheat-safe keyboard/mouse/scroll capture.
- Full 100% keyboard scan-code map (distinguishing Left/Right Shift/Ctrl/Alt, Numpad vs main Enter/arrows).
- Sliding-window CPS/KPS calculator + FPS Delta Spring mouse smoothing.

### Phase 2: Visual Renderer & Chibi Reyna Rig
- High-craft **Chibi Reyna** layered artwork + crisp vector/sprite **Full Keyboard**, **Gaming Mouse**, **CPS HUD**, and **RGB Desk** shaders/gradients.
- Smooth 60 FPS hand-to-key interpolation, click finger taps, blink timer, and Empress high-CPS aura.

### Phase 3: Standalone Lightweight Desktop Overlay (`reyna-desktop`)
- Borderless layered transparent Win32 window with per-pixel alpha (`UpdateLayeredWindow` or DirectComposition + `wgpu`/D2D).
- System tray menu, drag-lock toggle hotkey, opacity & scale sliders, `config.json` hot-reload.

### Phase 4: Native OBS Studio Plugin (`reyna-obs-plugin`)
- Native OBS `obs_source_info` implementation compiled as `reyna-overlay.dll`.
- Renders directly to OBS GPU (`gs_texture_t`) with true alpha transparency and native OBS Properties UI.
- Installer script targeting `C:\Program Files\obs-studio\obs-plugins\64bit\`.

### Phase 5: Verification & Tuning
- Test in Valorant (Practice Range / Borderless & Fullscreen) to confirm zero input interference, accurate key/mouse/CPS tracking, and verify RAM/CPU budget in Task Manager and OBS Studio.

---

## 8. Open Decisions Before Building
Before starting Phase 1, please confirm:
1. **Keyboard Size Default:** Do you want the **Full 100% keyboard** (with Numpad) shown by default, or **TKL (no Numpad)** so the overlay takes less horizontal screen space?
2. **OBS Plugin vs Build Setup:** Note that compiling a native OBS `.dll` plugin on Windows requires matching OBS's 64-bit C ABI (`obs.dll` in `C:\Program Files\obs-studio\bin\64bit\`). If any toolchain hurdle arises for the native `.dll`, should we fall back to an embedded OBS Browser Source only as Plan B while keeping Native OBS `.dll` as Plan A?

*(Note: Art assets are pre-decided—the agent will automatically source suitable assets online if available or generate custom layered Chibi Reyna & peripheral assets in `assets/themes/reyna-chibi/`.)*
