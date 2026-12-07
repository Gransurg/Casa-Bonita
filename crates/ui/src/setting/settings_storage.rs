use std::fs;
use std::path::PathBuf;

use crate::setting::settings_view::{
    AppearanceSettings, LineWidthMode, ReadingTheme, MAX_FONT_SIZE_PX, MIN_FONT_SIZE_PX,
};

pub fn config_file_path() -> Option<PathBuf> {
    if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME") {
        if !xdg.is_empty() {
            return Some(PathBuf::from(xdg).join("casa-bonita").join("appearance.conf"));
        }
    }

    let home = std::env::var_os("HOME")?;
    Some(
        PathBuf::from(home)
            .join(".config")
            .join("casa-bonita")
            .join("appearance.conf"),
    )
}

pub fn session_file_path() -> Option<PathBuf> {
    config_file_path().map(|p| p.with_file_name("session.conf"))
}

pub fn load_session() -> Option<String> {
    let path = session_file_path()?;
    let content = fs::read_to_string(path).ok()?;
    let email = content.trim().to_string();
    if email.is_empty() || email == "guest" {
        None
    } else {
        Some(email)
    }
}

pub fn save_session(email: &str) {
    if let Some(path) = session_file_path() {
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::write(path, email);
    }
}

pub fn load_appearance_settings() -> AppearanceSettings {
    let Some(path) = config_file_path() else {
        return AppearanceSettings::default();
    };

    let Ok(content) = fs::read_to_string(&path) else {
        return AppearanceSettings::default();
    };

    let mut settings = AppearanceSettings::default();

    for line in content.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, val)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let val = val.trim();

        match key {
            "theme" => {
                settings.theme = match val {
                    "sepia" => ReadingTheme::Sepia,
                    "dark" => ReadingTheme::Dark,
                    _ => ReadingTheme::Light,
                };
            }
            "font_family" => {
                if !val.is_empty() {
                    settings.font_family = val.to_string();
                }
            }
            "font_size_px" => {
                if let Ok(px) = val.parse::<i32>() {
                    settings.font_size_px =
                        px.clamp(MIN_FONT_SIZE_PX, MAX_FONT_SIZE_PX);
                }
            }
            "line_width" => {
                settings.line_width = match val {
                    "compact" => LineWidthMode::Compact,
                    "wide" => LineWidthMode::Wide,
                    _ => LineWidthMode::Comfortable,
                };
            }
            _ => {}
        }
    }

    settings
}

pub fn save_appearance_settings(settings: &AppearanceSettings) {
    let Some(path) = config_file_path() else {
        return;
    };

    if let Some(parent) = path.parent() {
        if let Err(err) = fs::create_dir_all(parent) {
            eprintln!("Не удалось создать директорию настроек {}: {err}", parent.display());
            return;
        }
    }

    let serialized = format!(
        "theme={}\nfont_family={}\nfont_size_px={}\nline_width={}\n",
        settings.theme.as_str(),
        settings.font_family,
        settings.font_size_px,
        settings.line_width.as_str(),
    );

    if let Err(err) = fs::write(&path, serialized) {
        eprintln!("Не удалось сохранить настройки в {}: {err}", path.display());
    }
}
