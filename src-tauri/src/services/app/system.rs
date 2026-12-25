//! What the system's own accessibility settings say, for Settings › Accessibility to follow.
//!
//! Only what the web view does not do or tell by itself: it reports higher contrast and reduced
//! motion on every system, and on Windows (WebView2) and Linux (GTK) it scales the text already.

use std::process::Command;

use serde::Serialize;

/// The system's choices; `None` where it has none, or does not say.
#[derive(Serialize, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SystemDisplay {
    /// Shapes beside colours ("Differentiate without colour").
    pub lane_shapes: Option<bool>,
    /// In percent.
    pub text_scale: Option<u32>,
    /// One of the settings' `color_vision`, from the colour filter that is on.
    pub color_vision: Option<String>,
    /// Higher contrast, where the web view does not report it.
    pub high_contrast: Option<bool>,
}

/// Ask the system. Never fails: what cannot be read is `None`.
pub fn display() -> SystemDisplay {
    if cfg!(target_os = "macos") {
        let read = |key: &str| says("/usr/bin/defaults", &["read", "com.apple.universalaccess", key]);
        SystemDisplay {
            // Not there until it is first turned on.
            lane_shapes: Some(read("differentiateWithoutColor").as_deref() == Some("1")),
            text_scale: Some(read("FontSizeCategory").and_then(|t| mac_text_scale(&t)).unwrap_or(100)),
            ..Default::default()
        }
    } else if cfg!(windows) {
        let read = |name: &str| says("reg", &["query", r"HKCU\Software\Microsoft\ColorFiltering", "/v", name]).and_then(|t| dword(&t));
        SystemDisplay {
            color_vision: (read("Active") == Some(1)).then(|| read("FilterType")).flatten().and_then(filter),
            ..Default::default()
        }
    } else {
        let high = says("gsettings", &["get", "org.gnome.desktop.a11y.interface", "high-contrast"]);
        SystemDisplay {
            high_contrast: high.map(|t| t == "true"),
            ..Default::default()
        }
    }
}

/// What a program prints, trimmed; `None` when it is missing or fails.
fn says(program: &str, args: &[&str]) -> Option<String> {
    let mut cmd = Command::new(program);
    cmd.args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let out = cmd.output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// The text size for all apps in macOS's `FontSizeCategory`, against its usual size ("L"). The
/// names are UIKit's content sizes, with the size of their body text.
fn mac_text_scale(plist: &str) -> Option<u32> {
    let line = plist.lines().find_map(|l| l.trim().strip_prefix("global = "))?;
    let body = match line.trim_end_matches(';').trim_matches('"').strip_prefix("UICTContentSizeCategory")? {
        "XS" => 14,
        "S" => 15,
        "M" => 16,
        "L" => 17,
        "XL" => 19,
        "XXL" => 21,
        "XXXL" => 23,
        "AccessibilityM" => 28,
        "AccessibilityL" => 33,
        "AccessibilityXL" | "AccessibilityXXL" | "AccessibilityXXXL" => 34,
        _ => return None,
    };
    Some(body * 100 / 17)
}

/// The number in what `reg query` prints: `    Active    REG_DWORD    0x1`.
fn dword(text: &str) -> Option<u32> {
    let hex = text.split_whitespace().last()?.strip_prefix("0x")?;
    u32::from_str_radix(hex, 16).ok()
}

/// The colours for a Windows colour filter; inverted colours say nothing about someone's eyes.
fn filter(kind: u32) -> Option<String> {
    let vision = match kind {
        0 | 2 => "mono",
        3 => "deutan",
        4 => "protan",
        5 => "tritan",
        _ => return None,
    };
    Some(vision.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mac_text_sizes() {
        let plist = |size: &str| format!("{{\n    \"com.apple.mail\" = Custom;\n    global = {size};\n    version = 1;\n}}");
        assert_eq!(mac_text_scale(&plist("UICTContentSizeCategoryL")), Some(100));
        assert_eq!(mac_text_scale(&plist("\"UICTContentSizeCategoryXXL\"")), Some(123));
        assert_eq!(mac_text_scale(&plist("UICTContentSizeCategoryAccessibilityXXXL")), Some(200));
        assert_eq!(mac_text_scale(&plist("DEFAULT")), None);
        assert_eq!(mac_text_scale(""), None);
    }

    #[test]
    fn windows_filters() {
        let printed = "\r\nHKEY_CURRENT_USER\\Software\\Microsoft\\ColorFiltering\r\n    FilterType    REG_DWORD    0x3\r\n\r\n";
        assert_eq!(dword(printed).and_then(filter).as_deref(), Some("deutan"));
        assert_eq!(filter(1), None);
        assert_eq!(dword("ERROR"), None);
    }

    #[test]
    fn asking_this_system_works() {
        let now = display();
        assert!(now.text_scale.is_none_or(|t| (80..=200).contains(&t)));
    }
}
