use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuId, MenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    ToggleMiniRadar,
    OpenCockpit,
    QuickAdd,
    ToggleStrictOffline,
    Quit,
}

pub struct TrayBridge {
    _tray: Option<TrayIcon>,
    offline_item: Option<CheckMenuItem>,
    id_open: MenuId,
    id_quick: MenuId,
    id_offline: MenuId,
    id_quit: MenuId,
}

impl TrayBridge {
    pub fn new(strict_offline: bool) -> Self {
        let menu = Menu::new();
        let open_item = MenuItem::new("Open Renewpane", true, None);
        let quick_item = MenuItem::new("Quick Add (Ctrl+Shift+R)", true, None);
        let offline_item = CheckMenuItem::new("Strict Offline Mode", true, strict_offline, None);
        let quit_item = MenuItem::new("Quit", true, None);

        let id_open = open_item.id().clone();
        let id_quick = quick_item.id().clone();
        let id_offline = offline_item.id().clone();
        let id_quit = quit_item.id().clone();

        let _ = menu.append(&open_item);
        let _ = menu.append(&quick_item);
        let _ = menu.append(&offline_item);
        let _ = menu.append(&quit_item);

        let icon = build_eclipse_tray_icon();
        let tray = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("Renewpane - Subscriptions & Free Trials, Offline")
            .with_icon(icon)
            .build()
            .ok();

        Self {
            _tray: tray,
            offline_item: Some(offline_item),
            id_open,
            id_quick,
            id_offline,
            id_quit,
        }
    }

    pub fn disabled() -> Self {
        Self {
            _tray: None,
            offline_item: None,
            id_open: MenuId::new(""),
            id_quick: MenuId::new(""),
            id_offline: MenuId::new(""),
            id_quit: MenuId::new(""),
        }
    }

    pub fn set_strict_offline(&self, checked: bool) {
        if let Some(item) = self.offline_item.as_ref() {
            item.set_checked(checked);
        }
    }

    pub fn poll_actions(&self) -> Vec<TrayAction> {
        let mut actions = Vec::new();
        while let Ok(ev) = TrayIconEvent::receiver().try_recv() {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = ev
            {
                actions.push(TrayAction::ToggleMiniRadar);
            }
        }
        while let Ok(ev) = MenuEvent::receiver().try_recv() {
            if ev.id == self.id_open {
                actions.push(TrayAction::OpenCockpit);
            } else if ev.id == self.id_quick {
                actions.push(TrayAction::QuickAdd);
            } else if ev.id == self.id_offline {
                actions.push(TrayAction::ToggleStrictOffline);
            } else if ev.id == self.id_quit {
                actions.push(TrayAction::Quit);
            }
        }
        actions
    }
}

fn build_eclipse_tray_icon() -> Icon {
    // 16x16 RGBA Eclipse Radar silhouette (Paper #F3F1EC 270-deg orbit + Coral #E2664B dot)
    let size = 16usize;
    let mut rgba = vec![0u8; size * size * 4];
    for y in 0..size {
        for x in 0..size {
            let idx = (y * size + x) * 4;
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;
            // Coral radar lock dot at top-right (11.5, 4.5, r=2.2)
            let dx = px - 11.5;
            let dy = py - 4.5;
            if dx * dx + dy * dy <= 4.84 {
                rgba[idx] = 0xE2;
                rgba[idx + 1] = 0x66;
                rgba[idx + 2] = 0x4B;
                rgba[idx + 3] = 0xFF;
                continue;
            }
            // Bold 270-deg radar orbit ring centered at (8, 8)
            let fx = px - 8.0;
            let fy = py - 8.0;
            let r = (fx * fx + fy * fy).sqrt();
            let in_open_notch = fx > 0.0 && fy < 0.0;
            if (3.5..=6.5).contains(&r) && !in_open_notch {
                rgba[idx] = 0xF3;
                rgba[idx + 1] = 0xF1;
                rgba[idx + 2] = 0xEC;
                rgba[idx + 3] = 0xFF;
            }
        }
    }
    Icon::from_rgba(rgba, size as u32, size as u32).expect("valid 16x16 icon")
}
