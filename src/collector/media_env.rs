use std::collections::BTreeMap;
use std::path::Path;

use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus,
};
use windows::Win32::Globalization::{
    GetLocaleInfoW, LOCALE_SISO3166CTRYNAME, LOCALE_SISO639LANGNAME,
};
use windows::Win32::UI::Input::KeyboardAndMouse::GetKeyboardLayout;
use windows::Win32::UI::WindowsAndMessaging::{
    SystemParametersInfoW, SPI_GETDESKWALLPAPER, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
};
use winreg::enums::HKEY_CURRENT_USER;
use winreg::RegKey;

use crate::collector::core::utf16_slice_to_string;
use crate::collector::ModuleData;
use crate::render::color::windows_accent_raw;

pub fn collect_win_theme() -> Option<ModuleData> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let key = hkcu
        .open_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize")
        .ok()?;
    let apps_light: u32 = key.get_value("AppsUseLightTheme").unwrap_or(0);
    let sys_light: u32 = key.get_value("SystemUsesLightTheme").unwrap_or(0);

    let apps = if apps_light == 1 { "Light" } else { "Dark" };
    let system = if sys_light == 1 { "Light" } else { "Dark" };
    let mode = if apps == system {
        apps.to_string()
    } else {
        format!("{apps} (System: {system})")
    };
    let accent = windows_accent_raw().to_hex();

    let mut fields = BTreeMap::new();
    fields.insert("mode".into(), mode);
    fields.insert("apps".into(), apps.to_string());
    fields.insert("system".into(), system.to_string());
    fields.insert("accent".into(), accent);

    Some(ModuleData::new(
        "win_theme",
        "Theme",
        "Windows {mode} (Accent {accent})",
        fields,
    ))
}

pub fn collect_wallpaper() -> Option<ModuleData> {
    let mut buf = [0u16; 512];
    unsafe {
        SystemParametersInfoW(
            SPI_GETDESKWALLPAPER,
            buf.len() as u32,
            Some(buf.as_mut_ptr() as *mut _),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
        .ok()?;
    }
    let full = utf16_slice_to_string(&buf);
    if full.is_empty() {
        return None;
    }
    let filename = Path::new(&full)
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| full.clone());

    let mut fields = BTreeMap::new();
    fields.insert("name".into(), filename);
    fields.insert("path".into(), full);

    Some(ModuleData::new("wallpaper", "Wallpaper", "{name}", fields))
}

pub fn collect_keyboard() -> Option<ModuleData> {
    let hkl = unsafe { GetKeyboardLayout(0) };
    let lang_id = (hkl.0 as usize & 0xFFFF) as u32;
    let mut lang_buf = [0u16; 32];
    let mut ctry_buf = [0u16; 32];

    unsafe {
        GetLocaleInfoW(lang_id, LOCALE_SISO639LANGNAME, Some(&mut lang_buf));
        GetLocaleInfoW(lang_id, LOCALE_SISO3166CTRYNAME, Some(&mut ctry_buf));
    }

    let lang = utf16_slice_to_string(&lang_buf);
    let country = utf16_slice_to_string(&ctry_buf);
    if lang.is_empty() {
        return None;
    }

    let code = if country.is_empty() {
        lang.clone()
    } else {
        format!("{lang}-{country}")
    };

    let mut fields = BTreeMap::new();
    fields.insert("layout".into(), code);
    fields.insert("lang".into(), lang);
    fields.insert("country".into(), country);

    Some(ModuleData::new("keyboard", "Keyboard", "{layout}", fields))
}

pub fn collect_media() -> Option<ModuleData> {
    let manager = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
        .ok()?
        .get()
        .ok()?;
    let session = manager.GetCurrentSession().ok()?;
    let props = session.TryGetMediaPropertiesAsync().ok()?.get().ok()?;
    let title = props.Title().ok()?.to_string();
    let artist = props
        .Artist()
        .ok()
        .map(|s| s.to_string())
        .unwrap_or_default();
    let album = props
        .AlbumTitle()
        .ok()
        .map(|s| s.to_string())
        .unwrap_or_default();

    if title.trim().is_empty() {
        return None;
    }

    let status = session
        .GetPlaybackInfo()
        .ok()
        .and_then(|i| i.PlaybackStatus().ok())
        .map(|s| match s {
            GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing => "Playing",
            GlobalSystemMediaTransportControlsSessionPlaybackStatus::Paused => "Paused",
            _ => "Stopped",
        })
        .unwrap_or("Active");

    let mut fields = BTreeMap::new();
    fields.insert("title".into(), title.trim().to_string());
    fields.insert("artist".into(), artist.trim().to_string());
    fields.insert("album".into(), album.trim().to_string());
    fields.insert("status".into(), status.to_string());

    Some(ModuleData::new(
        "media",
        "Media",
        "{?artist}{artist} - {/}{title} [{status}]",
        fields,
    ))
}
