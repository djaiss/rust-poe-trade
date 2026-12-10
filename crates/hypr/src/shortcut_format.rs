//! Conversion of APT shortcuts (`"Ctrl + Alt + D"`, `ipc/KeyToCode.ts`) to Hyprland bind keys
//! (`"CTRL + ALT + D"`, xkb keysym names). See `contracts/config.md`.

use crate::{Error, Result};

fn key_to_keysym(key: &str) -> Option<String> {
    let named = match key {
        "Backspace" => "BackSpace",
        "Tab" => "Tab",
        "Enter" => "Return",
        "CapsLock" => "Caps_Lock",
        "Escape" => "Escape",
        "Space" => "space",
        "PageUp" => "Prior",
        "PageDown" => "Next",
        "End" => "End",
        "Home" => "Home",
        "ArrowLeft" => "Left",
        "ArrowUp" => "Up",
        "ArrowRight" => "Right",
        "ArrowDown" => "Down",
        "Insert" => "Insert",
        "Delete" => "Delete",
        "NumpadMultiply" => "KP_Multiply",
        "NumpadAdd" => "KP_Add",
        "NumpadSubtract" => "KP_Subtract",
        "NumpadDecimal" => "KP_Decimal",
        "NumpadDivide" => "KP_Divide",
        "Semicolon" => "semicolon",
        "Equal" => "equal",
        "Comma" => "comma",
        "Minus" => "minus",
        "Period" => "period",
        "Slash" => "slash",
        "Backquote" => "grave",
        "BracketLeft" => "bracketleft",
        "Backslash" => "backslash",
        "BracketRight" => "bracketright",
        "Quote" => "apostrophe",
        _ => "",
    };
    if !named.is_empty() {
        return Some(named.to_owned());
    }
    if let Some(digit) = key.strip_prefix("Numpad")
        && digit.len() == 1
        && digit.chars().all(|c| c.is_ascii_digit())
    {
        return Some(format!("KP_{digit}"));
    }
    let is_letter_or_digit = key.len() == 1 && key.chars().all(|c| c.is_ascii_alphanumeric());
    let is_function = key
        .strip_prefix('F')
        .and_then(|n| n.parse::<u8>().ok())
        .is_some_and(|n| (1..=24).contains(&n));
    (is_letter_or_digit || is_function).then(|| key.to_ascii_uppercase())
}

/// Converts an APT shortcut to a Hyprland bind key string.
pub fn to_hyprland(shortcut: &str) -> Result<String> {
    let parts: Vec<&str> = shortcut.split(" + ").map(str::trim).collect();
    let (key, mods) = parts
        .split_last()
        .ok_or_else(|| Error::Shortcut(shortcut.to_owned()))?;
    let mut out = Vec::with_capacity(parts.len());
    for m in mods {
        out.push(match *m {
            "Ctrl" => "CTRL".to_owned(),
            "Shift" => "SHIFT".to_owned(),
            "Alt" => "ALT".to_owned(),
            _ => return Err(Error::Shortcut(shortcut.to_owned())),
        });
    }
    out.push(key_to_keysym(key).ok_or_else(|| Error::Shortcut(shortcut.to_owned()))?);
    Ok(out.join(" + "))
}

/// Builds the quick price check shortcut from APT's `hotkeyHold` and `hotkey`.
#[must_use]
pub fn hold_shortcut(hold: &str, key: &str) -> String {
    format!("{hold} + {key}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_apt_defaults() {
        assert_eq!(to_hyprland("Ctrl + D").unwrap(), "CTRL + D");
        assert_eq!(to_hyprland("Ctrl + Alt + D").unwrap(), "CTRL + ALT + D");
        assert_eq!(to_hyprland("Shift + Space").unwrap(), "SHIFT + space");
        assert_eq!(
            to_hyprland(&hold_shortcut("Ctrl", "D")).unwrap(),
            "CTRL + D"
        );
    }

    #[test]
    fn converts_named_keys() {
        assert_eq!(to_hyprland("F5").unwrap(), "F5");
        assert_eq!(to_hyprland("Alt + Backquote").unwrap(), "ALT + grave");
        assert_eq!(to_hyprland("Numpad7").unwrap(), "KP_7");
        assert_eq!(to_hyprland("Ctrl + ArrowUp").unwrap(), "CTRL + Up");
    }

    #[test]
    fn rejects_unknown() {
        assert!(to_hyprland("Super + D").is_err());
        assert!(to_hyprland("Ctrl + Banana").is_err());
        assert!(to_hyprland("F25").is_err());
    }
}
