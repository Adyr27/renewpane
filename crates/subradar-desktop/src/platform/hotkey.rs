use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager};
use iced::keyboard;

pub fn parse_hotkey(spec: &str) -> Result<HotKey, String> {
    let mut mods = Modifiers::empty();
    let mut key_code: Option<Code> = None;

    for part in spec.split('+').map(|s| s.trim()).filter(|s| !s.is_empty()) {
        match part.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => mods |= Modifiers::CONTROL,
            "shift" => mods |= Modifiers::SHIFT,
            "alt" => mods |= Modifiers::ALT,
            "win" | "super" | "meta" => mods |= Modifiers::SUPER,
            other => {
                if key_code.is_some() {
                    return Err(format!("Multiple keys in shortcut: '{spec}'"));
                }
                key_code = Some(parse_key_code(other)?);
            }
        }
    }

    let code = key_code.ok_or_else(|| format!("Missing key in shortcut: '{spec}'"))?;
    if mods.is_empty() {
        return Err("Shortcut must include at least one modifier (Ctrl, Alt, Shift)".to_string());
    }
    Ok(HotKey::new(Some(mods), code))
}

fn parse_key_code(raw: &str) -> Result<Code, String> {
    match raw {
        "a" => Ok(Code::KeyA),
        "b" => Ok(Code::KeyB),
        "c" => Ok(Code::KeyC),
        "d" => Ok(Code::KeyD),
        "e" => Ok(Code::KeyE),
        "f" => Ok(Code::KeyF),
        "g" => Ok(Code::KeyG),
        "h" => Ok(Code::KeyH),
        "i" => Ok(Code::KeyI),
        "j" => Ok(Code::KeyJ),
        "k" => Ok(Code::KeyK),
        "l" => Ok(Code::KeyL),
        "m" => Ok(Code::KeyM),
        "n" => Ok(Code::KeyN),
        "o" => Ok(Code::KeyO),
        "p" => Ok(Code::KeyP),
        "q" => Ok(Code::KeyQ),
        "r" => Ok(Code::KeyR),
        "s" => Ok(Code::KeyS),
        "t" => Ok(Code::KeyT),
        "u" => Ok(Code::KeyU),
        "v" => Ok(Code::KeyV),
        "w" => Ok(Code::KeyW),
        "x" => Ok(Code::KeyX),
        "y" => Ok(Code::KeyY),
        "z" => Ok(Code::KeyZ),
        "0" => Ok(Code::Digit0),
        "1" => Ok(Code::Digit1),
        "2" => Ok(Code::Digit2),
        "3" => Ok(Code::Digit3),
        "4" => Ok(Code::Digit4),
        "5" => Ok(Code::Digit5),
        "6" => Ok(Code::Digit6),
        "7" => Ok(Code::Digit7),
        "8" => Ok(Code::Digit8),
        "9" => Ok(Code::Digit9),
        "space" => Ok(Code::Space),
        "f1" => Ok(Code::F1),
        "f2" => Ok(Code::F2),
        "f3" => Ok(Code::F3),
        "f4" => Ok(Code::F4),
        "f5" => Ok(Code::F5),
        "f6" => Ok(Code::F6),
        "f7" => Ok(Code::F7),
        "f8" => Ok(Code::F8),
        "f9" => Ok(Code::F9),
        "f10" => Ok(Code::F10),
        "f11" => Ok(Code::F11),
        "f12" => Ok(Code::F12),
        _ => Err(format!("Unsupported key '{raw}'")),
    }
}

pub fn format_recorded_hotkey(mods: keyboard::Modifiers, key: &keyboard::Key) -> Option<String> {
    if mods.is_empty() {
        return None;
    }

    let key_label = match key {
        keyboard::Key::Character(c) => {
            let s = c.as_str().trim();
            if s.len() == 1 && s.chars().all(|ch| ch.is_ascii_alphanumeric()) {
                s.to_ascii_uppercase()
            } else {
                return None;
            }
        }
        keyboard::Key::Named(named) => match named {
            keyboard::key::Named::Space => "Space".to_string(),
            keyboard::key::Named::F1 => "F1".to_string(),
            keyboard::key::Named::F2 => "F2".to_string(),
            keyboard::key::Named::F3 => "F3".to_string(),
            keyboard::key::Named::F4 => "F4".to_string(),
            keyboard::key::Named::F5 => "F5".to_string(),
            keyboard::key::Named::F6 => "F6".to_string(),
            keyboard::key::Named::F7 => "F7".to_string(),
            keyboard::key::Named::F8 => "F8".to_string(),
            keyboard::key::Named::F9 => "F9".to_string(),
            keyboard::key::Named::F10 => "F10".to_string(),
            keyboard::key::Named::F11 => "F11".to_string(),
            keyboard::key::Named::F12 => "F12".to_string(),
            _ => return None,
        },
        _ => return None,
    };

    let mut parts = Vec::new();
    if mods.control() {
        parts.push("Ctrl".to_string());
    }
    if mods.alt() {
        parts.push("Alt".to_string());
    }
    if mods.shift() {
        parts.push("Shift".to_string());
    }
    if mods.logo() {
        parts.push("Win".to_string());
    }
    if parts.is_empty() {
        return None;
    }
    parts.push(key_label);
    Some(parts.join("+"))
}

pub struct HotkeyBridge {
    manager: Option<GlobalHotKeyManager>,
    active_hotkey: Option<HotKey>,
    pub conflict_banner: Option<String>,
}

impl HotkeyBridge {
    pub fn new(initial_spec: &str) -> Self {
        let manager = GlobalHotKeyManager::new().ok();
        let mut bridge = Self {
            manager,
            active_hotkey: None,
            conflict_banner: None,
        };
        if let Err(err) = bridge.register_spec(initial_spec) {
            bridge.conflict_banner = Some(err);
        }
        bridge
    }

    pub fn disabled() -> Self {
        Self {
            manager: None,
            active_hotkey: None,
            conflict_banner: None,
        }
    }

    pub fn register_spec(&mut self, spec: &str) -> Result<(), String> {
        let hotkey = parse_hotkey(spec)?;
        let Some(manager) = self.manager.as_ref() else {
            let msg = format!("Shortcut '{spec}' unavailable (hotkey manager failed)");
            self.conflict_banner = Some(msg.clone());
            return Err(msg);
        };

        if let Some(prev) = self.active_hotkey.take() {
            let _ = manager.unregister(prev);
        }

        match manager.register(hotkey) {
            Ok(()) => {
                self.active_hotkey = Some(hotkey);
                self.conflict_banner = None;
                Ok(())
            }
            Err(_) => {
                let msg = format!(
                    "Shortcut '{spec}' unavailable (already in use) — click to record another"
                );
                self.conflict_banner = Some(msg.clone());
                Err(msg)
            }
        }
    }

    pub fn poll_pressed(&self) -> bool {
        let Some(active) = self.active_hotkey else {
            return false;
        };
        let rx = GlobalHotKeyEvent::receiver();
        let mut fired = false;
        while let Ok(ev) = rx.try_recv() {
            if ev.id == active.id() && ev.state == global_hotkey::HotKeyState::Pressed {
                fired = true;
            }
        }
        fired
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_hotkey_valid_and_invalid() {
        assert!(parse_hotkey("Ctrl+Shift+R").is_ok());
        assert!(parse_hotkey("Alt+F2").is_ok());
        assert!(parse_hotkey("R").is_err());
        assert!(parse_hotkey("Ctrl+").is_err());
    }

    #[test]
    fn format_recorded_hotkey_requires_modifier() {
        let key = keyboard::Key::Character("r".into());
        assert_eq!(
            format_recorded_hotkey(keyboard::Modifiers::empty(), &key),
            None
        );
        assert_eq!(
            format_recorded_hotkey(keyboard::Modifiers::CTRL | keyboard::Modifiers::SHIFT, &key),
            Some("Ctrl+Shift+R".to_string())
        );
    }
}
