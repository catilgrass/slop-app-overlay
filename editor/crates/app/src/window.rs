//! Window placement restore and tiling window manager detection.

use gpui::{App, Bounds, Window, WindowBounds, point, px, size};

use crate::state::UiState;

/// Detects whether the process is running under a known tiling window manager.
pub fn is_tiling_window_manager() -> bool {
    if cfg!(target_os = "windows") || cfg!(target_os = "macos") {
        return false;
    }
    is_tiling(|name| std::env::var(name).ok())
}

/// Restores the window bounds recorded in the UI state.
pub fn restore_window_bounds(ui_state: &UiState, tiling: bool, cx: &App) -> WindowBounds {
    let window_size = size(px(ui_state.width), px(ui_state.height));
    if tiling {
        return WindowBounds::centered(None, window_size, cx);
    }
    let display = ui_state.window_display.as_deref().and_then(|uuid| {
        cx.displays().into_iter().find(|display| {
            display
                .uuid()
                .is_ok_and(|identifier| identifier.to_string() == uuid)
        })
    });
    let bounds = display.map_or_else(
        || Bounds::centered(None, window_size, cx),
        |display| {
            let visible = display.visible_bounds();
            let width = ui_state.width.min(visible.size.width.as_f32());
            let height = ui_state.height.min(visible.size.height.as_f32());
            let restore_size = size(px(width), px(height));
            match (ui_state.window_x, ui_state.window_y) {
                (Some(x), Some(y)) if width > 0. && height > 0. => {
                    let min_x = visible.origin.x.as_f32();
                    let min_y = visible.origin.y.as_f32();
                    let max_x = min_x + (visible.size.width.as_f32() - width).max(0.);
                    let max_y = min_y + (visible.size.height.as_f32() - height).max(0.);
                    Bounds::new(
                        point(px(x.clamp(min_x, max_x)), px(y.clamp(min_y, max_y))),
                        restore_size,
                    )
                }
                _ => Bounds::centered(Some(display.id()), restore_size, cx),
            }
        },
    );
    if ui_state.window_maximized {
        WindowBounds::Maximized(bounds)
    } else {
        WindowBounds::Windowed(bounds)
    }
}

/// Copies the current window metrics into the UI state and reports whether it changed.
pub fn sync_window_state(state: &mut UiState, window: &Window, cx: &App) -> bool {
    let bounds = window.window_bounds().get_bounds();
    let width = bounds.size.width.as_f32();
    let height = bounds.size.height.as_f32();
    let x = bounds.origin.x.as_f32();
    let y = bounds.origin.y.as_f32();
    let display = window
        .display(cx)
        .and_then(|display| display.uuid().ok().map(|identifier| identifier.to_string()));
    let maximized = window.is_maximized();
    let changed = (state.width - width).abs() >= f32::EPSILON
        || (state.height - height).abs() >= f32::EPSILON
        || state.window_x != Some(x)
        || state.window_y != Some(y)
        || state.window_display != display
        || state.window_maximized != maximized;
    if changed {
        state.width = width;
        state.height = height;
        state.window_x = Some(x);
        state.window_y = Some(y);
        state.window_display = display;
        state.window_maximized = maximized;
    }
    changed
}

fn is_tiling(value: impl Fn(&str) -> Option<String>) -> bool {
    if SOCKETS
        .iter()
        .any(|socket| value(socket).is_some_and(|held| !held.is_empty()))
    {
        return true;
    }
    SESSIONS.iter().any(|session| {
        value(session).is_some_and(|named| {
            MANAGERS
                .iter()
                .any(|manager| named.to_ascii_lowercase().contains(manager))
        })
    })
}

const SOCKETS: [&str; 4] = [
    "SWAYSOCK",
    "I3SOCK",
    "HYPRLAND_INSTANCE_SIGNATURE",
    "NIRI_SOCKET",
];
const SESSIONS: [&str; 3] = [
    "XDG_CURRENT_DESKTOP",
    "XDG_SESSION_DESKTOP",
    "DESKTOP_SESSION",
];
const MANAGERS: [&str; 4] = ["sway", "i3", "hyprland", "niri"];

#[cfg(test)]
mod tests {
    use super::is_tiling;

    #[test]
    fn detects_tiling_window_managers() {
        assert!(is_tiling(|name| match name {
            "SWAYSOCK" => Some("/run/user/1000/sway-ipc.sock".to_string()),
            _ => None,
        }));
        assert!(is_tiling(|name| match name {
            "HYPRLAND_INSTANCE_SIGNATURE" => Some("abc".to_string()),
            _ => None,
        }));
        assert!(is_tiling(|name| match name {
            "XDG_CURRENT_DESKTOP" => Some("Hyprland".to_string()),
            _ => None,
        }));
        assert!(is_tiling(|name| match name {
            "DESKTOP_SESSION" => Some("i3".to_string()),
            _ => None,
        }));
        assert!(!is_tiling(|name| match name {
            "SWAYSOCK" => Some(String::new()),
            "XDG_CURRENT_DESKTOP" => Some("GNOME".to_string()),
            _ => None,
        }));
        assert!(!is_tiling(|_| None));
    }
}
