//! Key bindings. The defaults live here; a `keys.json` file next to the exe (or in
//! %APPDATA%\QuickEdit3D) overrides any of them, so the keyboard can be changed without
//! rebuilding the program.
//!
//! keys.json is a flat object: `{ "action": "Key", "action": "Ctrl+Shift+Key", ... }`
//! or with several alternatives: `{ "undo": ["Ctrl+Z", "Alt+Backspace"] }`.
//! Modifiers: Ctrl (or Cmd), Shift, Alt. Keys: A-Z, 0-9, F1-F12, Home, End, Space,
//! Delete, Backspace, Enter, Escape, Tab, PageUp, PageDown, Up, Down, Left, Right.
//! An empty string disables an action.

use std::collections::HashMap;
use std::sync::OnceLock;

pub struct Combo {
    mods: egui::Modifiers,
    key: egui::Key,
}

pub struct KeyMap {
    map: HashMap<String, Vec<Combo>>,
}

/// Every action the keyboard can trigger, with its default binding.
/// Several alternatives are separated by `|`.
pub const DEFAULTS: &[(&str, &str)] = &[
    ("palette", "Shift+Space"),
    ("debug", "F12"),
    ("open", "Ctrl+O"),
    ("save", "Ctrl+S"),
    ("save_as", "Ctrl+Shift+S"),
    ("print", "Ctrl+P"),
    ("undo", "Ctrl+Z"),
    ("redo", "Ctrl+Shift+Z"),
    ("duplicate", "Ctrl+D"),
    ("new_plate", "Ctrl+N"),
    ("select_all", "Ctrl+A"),
    ("group", "Ctrl+G"),
    ("ungroup", "Ctrl+Shift+G"),
    ("lock", "Ctrl+L"),
    ("show_all", "Ctrl+Alt+Q"),
    ("smooth", "F3"),
    ("wireframe", "F4"),
    ("delete", "Delete | Backspace"),
    ("gizmo_hide", "Shift+Q"),
    ("gizmo_move", "W"),
    ("gizmo_rotate", "Q"),
    ("gizmo_scale", "E"),
    ("measure", "Shift+T"),
    ("text", "Ctrl+Shift+Alt+T"),
    ("paint", "M"),
    ("faces", "S"),
    ("sculpt", "B"),
    ("sketch", "K"),
    ("arrange", "A"),
    ("hide", "Ctrl+Q"),
    ("isolate", "Alt+Q"),
    ("section", "Ctrl+Shift+Alt+C"),
    ("lay_flat", "L"),
    ("drop", "D"),
    ("frame_sel", "Shift+Z"),
    ("frame_all", "Ctrl+Alt+Z"),
    ("ortho", "Shift+V"),
    ("view_front", "F"),
    ("view_right", "J"),
    ("view_top", "T"),
    ("view_iso", "P"),
    ("help", "F1 | Ctrl+J"),
];

fn key_from(name: &str) -> Option<egui::Key> {
    use egui::Key;
    let n = name.trim();
    let up = n.to_ascii_uppercase();
    match up.as_str() {
        "HOME" => Some(Key::Home),
        "END" => Some(Key::End),
        "SPACE" | "空格" => Some(Key::Space),
        "DELETE" | "DEL" => Some(Key::Delete),
        "BACKSPACE" => Some(Key::Backspace),
        "ENTER" | "RETURN" => Some(Key::Enter),
        "ESCAPE" | "ESC" => Some(Key::Escape),
        "TAB" => Some(Key::Tab),
        "PAGEUP" | "PGUP" => Some(Key::PageUp),
        "PAGEDOWN" | "PGDN" => Some(Key::PageDown),
        "UP" => Some(Key::ArrowUp),
        "DOWN" => Some(Key::ArrowDown),
        "LEFT" => Some(Key::ArrowLeft),
        "RIGHT" => Some(Key::ArrowRight),
        "INSERT" => Some(Key::Insert),
        "PLUS" => Some(Key::Plus),
        "MINUS" => Some(Key::Minus),
        _ => {
            if let Some(num) = up.strip_prefix('F').and_then(|d| d.parse::<u8>().ok()) {
                return match num {
                    1 => Some(Key::F1),
                    2 => Some(Key::F2),
                    3 => Some(Key::F3),
                    4 => Some(Key::F4),
                    5 => Some(Key::F5),
                    6 => Some(Key::F6),
                    7 => Some(Key::F7),
                    8 => Some(Key::F8),
                    9 => Some(Key::F9),
                    10 => Some(Key::F10),
                    11 => Some(Key::F11),
                    12 => Some(Key::F12),
                    _ => None,
                };
            }
            if up.len() == 1 {
                let c = up.chars().next().unwrap();
                return match c {
                    'A' => Some(Key::A),
                    'B' => Some(Key::B),
                    'C' => Some(Key::C),
                    'D' => Some(Key::D),
                    'E' => Some(Key::E),
                    'F' => Some(Key::F),
                    'G' => Some(Key::G),
                    'H' => Some(Key::H),
                    'I' => Some(Key::I),
                    'J' => Some(Key::J),
                    'K' => Some(Key::K),
                    'L' => Some(Key::L),
                    'M' => Some(Key::M),
                    'N' => Some(Key::N),
                    'O' => Some(Key::O),
                    'P' => Some(Key::P),
                    'Q' => Some(Key::Q),
                    'R' => Some(Key::R),
                    'S' => Some(Key::S),
                    'T' => Some(Key::T),
                    'U' => Some(Key::U),
                    'V' => Some(Key::V),
                    'W' => Some(Key::W),
                    'X' => Some(Key::X),
                    'Y' => Some(Key::Y),
                    'Z' => Some(Key::Z),
                    '0' => Some(Key::Num0),
                    '1' => Some(Key::Num1),
                    '2' => Some(Key::Num2),
                    '3' => Some(Key::Num3),
                    '4' => Some(Key::Num4),
                    '5' => Some(Key::Num5),
                    '6' => Some(Key::Num6),
                    '7' => Some(Key::Num7),
                    '8' => Some(Key::Num8),
                    '9' => Some(Key::Num9),
                    _ => None,
                };
            }
            None
        }
    }
}

/// "Ctrl+Shift+Alt+C" → one combo. Unknown pieces are skipped (so a typo only drops that
/// one binding instead of breaking the whole file).
fn parse_combo(s: &str) -> Option<Combo> {
    let mut mods = egui::Modifiers::NONE;
    let mut key = None;
    for part in s.split('+').map(str::trim).filter(|p| !p.is_empty()) {
        match part.to_ascii_lowercase().as_str() {
            "ctrl" | "control" | "cmd" | "command" => mods |= egui::Modifiers::COMMAND,
            "shift" => mods |= egui::Modifiers::SHIFT,
            "alt" | "option" => mods |= egui::Modifiers::ALT,
            "ctrl+" => mods |= egui::Modifiers::COMMAND,
            _ => {
                if let Some(k) = key_from(part) {
                    key = Some(k);
                }
            }
        }
    }
    key.map(|key| Combo { mods, key })
}

fn parse_list(s: &str) -> Vec<Combo> {
    s.split('|').filter_map(parse_combo).collect()
}

impl KeyMap {
    fn built_in() -> Self {
        let mut map = HashMap::new();
        for (action, combos) in DEFAULTS {
            map.insert((*action).to_string(), parse_list(combos));
        }
        Self { map }
    }

    /// Where a user file may live, first one wins.
    fn user_paths() -> Vec<std::path::PathBuf> {
        let mut v = Vec::new();
        if let Some(dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf())) {
            v.push(dir.join("keys.json"));
        }
        if let Some(dir) = eframe::storage_dir("QuickEdit3D") {
            v.push(dir.join("keys.json"));
        }
        v
    }

    pub fn load() -> Self {
        let mut km = Self::built_in();
        for path in Self::user_paths() {
            let Ok(text) = std::fs::read_to_string(&path) else { continue };
            log::info!("keys: reading {}", path.display());
            let Ok(json) = serde_json::from_str::<serde_json::Value>(&text) else {
                log::warn!("keys: {} is not valid JSON, keeping the defaults", path.display());
                break;
            };
            let Some(obj) = json.as_object() else { break };
            for (action, value) in obj {
                let mut combos = Vec::new();
                match value {
                    serde_json::Value::String(s) => combos = parse_list(s),
                    serde_json::Value::Array(items) => {
                        for it in items {
                            if let Some(s) = it.as_str() {
                                combos.extend(parse_list(s));
                            }
                        }
                    }
                    _ => {}
                }
                log::info!("keys: {action} = {value}");
                km.map.insert(action.clone(), combos);
            }
            break;
        }
        km
    }

    pub fn combos(&self, action: &str) -> &[Combo] {
        self.map.get(action).map(|v| v.as_slice()).unwrap_or(&[])
    }
}

fn map() -> &'static KeyMap {
    static MAP: OnceLock<KeyMap> = OnceLock::new();
    MAP.get_or_init(KeyMap::load)
}

/// Same modifiers? `command` counts as Ctrl on Windows/Linux, and nothing else may be
/// held: pressing Alt+Q must not match a plain `Q` binding.
fn same_mods(down: egui::Modifiers, wanted: egui::Modifiers) -> bool {
    (down.ctrl || down.command) == (wanted.ctrl || wanted.command)
        && down.shift == wanted.shift
        && down.alt == wanted.alt
}

/// True (and consumes the key) when any binding of `action` was pressed this frame.
///
/// Matched exactly, unlike `egui`'s `consume_shortcut`, which ignores extra Shift/Alt —
/// that made the first binding checked win: `Q` (rotate gizmo) swallowed `Alt+Q`
/// (isolate) and `Ctrl+Z` (undo) swallowed `Ctrl+Alt+Z` (frame all).
///
/// `egui-winit` turns Ctrl+C / X / V into `Copy` / `Cut` / `Paste` events instead of key
/// events, so a binding like `Ctrl+Shift+Alt+C` would never arrive. Those three are
/// therefore also matched here, against the modifiers that are held at the time.
pub fn pressed(ctx: &egui::Context, action: &str) -> bool {
    let combos = map().combos(action);
    if combos.is_empty() {
        return false;
    }
    let hit = ctx.input_mut(|i| {
        let held = i.modifiers;
        let mut hit = false;
        i.events.retain(|e| {
            let (k, m) = match e {
                egui::Event::Key { key, pressed: true, modifiers, .. } => (*key, *modifiers),
                egui::Event::Copy => (egui::Key::C, held),
                egui::Event::Cut => (egui::Key::X, held),
                egui::Event::Paste(_) => (egui::Key::V, held),
                _ => return true,
            };
            if combos.iter().any(|c| c.key == k && same_mods(m, c.mods)) {
                hit = true;
                false
            } else {
                true
            }
        });
        hit
    });
    if hit {
        log::info!("keys: {action}");
    }
    hit
}

/// Human-readable binding for the help window: "Shift+F" style.
pub fn label(action: &str, fallback: &str) -> String {
    let combos = map().combos(action);
    if combos.is_empty() {
        return fallback.to_string();
    }
    let mut parts = Vec::new();
    for c in combos {
        let mut s = String::new();
        if c.mods.command {
            s.push_str("Ctrl+");
        }
        if c.mods.shift {
            s.push_str("Shift+");
        }
        if c.mods.alt {
            s.push_str("Alt+");
        }
        s.push_str(c.key.name());
        parts.push(s);
    }
    parts.join(" / ")
}
