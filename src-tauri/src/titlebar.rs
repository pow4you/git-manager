//! Title bar colors. On Windows 11 the caption, its text and the window border are set through
//! DWM, so the native bar matches the app's toolbar while keeping the system buttons and snap
//! layouts. Older Windows versions and other systems ignore this.

/// Parses `#rgb`, `#rrggbb` or `rgb(r, g, b)` (what `getComputedStyle` returns).
pub fn parse_color(s: &str) -> Option<(u8, u8, u8)> {
    let s = s.trim();
    if let Some(hex) = s.strip_prefix('#') {
        let full: String = match hex.len() {
            3 => hex.chars().flat_map(|c| [c, c]).collect(),
            6 => hex.to_string(),
            _ => return None,
        };
        let v = u32::from_str_radix(&full, 16).ok()?;
        return Some(((v >> 16) as u8, (v >> 8) as u8, v as u8));
    }
    let inner = s
        .strip_prefix("rgb(")
        .or_else(|| s.strip_prefix("rgba("))?
        .strip_suffix(')')?;
    let mut parts = inner
        .split([',', ' ', '/'])
        .filter(|p| !p.is_empty())
        .map(|p| {
            p.parse::<f32>()
                .ok()
                .map(|v| v.round().clamp(0.0, 255.0) as u8)
        });
    Some((parts.next()??, parts.next()??, parts.next()??))
}

#[cfg(windows)]
pub fn apply(window: &tauri::WebviewWindow, background: &str, text: &str) -> Result<(), String> {
    use std::ffi::c_void;
    use windows_sys::Win32::Graphics::Dwm::{
        DWMWA_BORDER_COLOR, DWMWA_CAPTION_COLOR, DWMWA_TEXT_COLOR, DwmSetWindowAttribute,
    };
    let bg = parse_color(background).ok_or(format!("Not a color: {background}"))?;
    let fg = parse_color(text).ok_or(format!("Not a color: {text}"))?;
    // COLORREF is 0x00BBGGRR.
    let colorref =
        |(r, g, b): (u8, u8, u8)| u32::from(r) | (u32::from(g) << 8) | (u32::from(b) << 16);
    let hwnd = window.hwnd().map_err(|e| e.to_string())?.0;
    for (attr, value) in [
        (DWMWA_CAPTION_COLOR, colorref(bg)),
        (DWMWA_BORDER_COLOR, colorref(bg)),
        (DWMWA_TEXT_COLOR, colorref(fg)),
    ] {
        // Fails on Windows 10, which has no caption color; the system bar stays as it is.
        unsafe {
            DwmSetWindowAttribute(
                hwnd,
                attr as _,
                &value as *const u32 as *const c_void,
                std::mem::size_of::<u32>() as u32,
            );
        }
    }
    Ok(())
}

/// Title bar colors exist only on Windows; elsewhere this does nothing.
#[cfg(not(windows))]
pub fn apply(_window: &tauri::WebviewWindow, _background: &str, _text: &str) -> Result<(), String> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_css_colors() {
        assert_eq!(parse_color("#e9eef5"), Some((0xe9, 0xee, 0xf5)));
        assert_eq!(parse_color(" #fff "), Some((255, 255, 255)));
        assert_eq!(parse_color("rgb(19, 26, 36)"), Some((19, 26, 36)));
        assert_eq!(parse_color("rgb(19 26 36 / 0.5)"), Some((19, 26, 36)));
        assert_eq!(parse_color("var(--x)"), None);
        assert_eq!(parse_color("#12345"), None);
    }
}
