use std::mem::size_of;
use std::path::PathBuf;

use windows::core::{PCWSTR, PWSTR};
use windows::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OFN_PATHMUSTEXIST, OPENFILENAMEW,
};

pub fn pick_logo_file() -> Option<PathBuf> {
    let filter: Vec<u16> =
        "Images and Art (*.png;*.jpg;*.jpeg;*.webp;*.txt;*.ans)\0*.png;*.jpg;*.jpeg;*.webp;*.txt;*.ans\0Images (*.png;*.jpg;*.jpeg;*.webp)\0*.png;*.jpg;*.jpeg;*.webp\0Text and ANSI Art (*.txt;*.ans)\0*.txt;*.ans\0All Files (*.*)\0*.*\0\0"
            .encode_utf16()
            .collect();
    let title: Vec<u16> = "Select logo image or art file\0".encode_utf16().collect();
    let mut file_buf = vec![0u16; 4096];

    let mut ofn = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        lpstrFilter: PCWSTR(filter.as_ptr()),
        lpstrFile: PWSTR(file_buf.as_mut_ptr()),
        nMaxFile: file_buf.len() as u32,
        lpstrTitle: PCWSTR(title.as_ptr()),
        Flags: OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR,
        ..Default::default()
    };

    let ok = unsafe { GetOpenFileNameW(&mut ofn).as_bool() };
    if !ok {
        return None;
    }
    let len = file_buf.iter().position(|&c| c == 0).unwrap_or(0);
    if len == 0 {
        return None;
    }
    Some(PathBuf::from(String::from_utf16_lossy(&file_buf[..len])))
}

pub fn normalize_dropped_path(raw: &str) -> Option<PathBuf> {
    let mut s = raw.trim();
    if let Some(rest) = s.strip_prefix("& ") {
        s = rest.trim();
    }
    s = s.trim_matches(|c| c == '"' || c == '\'' || c == '\r' || c == '\n');
    if s.is_empty() {
        return None;
    }
    let p = PathBuf::from(s);
    if p.is_file() {
        Some(p)
    } else {
        None
    }
}

pub fn logo_source_for_path(path: &std::path::Path) -> String {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let clean = path.display().to_string();
    if matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp") {
        format!("image:{clean}")
    } else {
        format!("file:{clean}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_image_and_text_logo_sources() {
        assert_eq!(
            logo_source_for_path(std::path::Path::new("C:\\pic\\logo.PNG")),
            "image:C:\\pic\\logo.PNG"
        );
        assert_eq!(
            logo_source_for_path(std::path::Path::new("C:\\art\\banner.ans")),
            "file:C:\\art\\banner.ans"
        );
    }
}
