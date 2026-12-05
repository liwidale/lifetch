use std::env;
use std::path::{Path, PathBuf};

pub fn resolve_config_path(explicit: Option<&Path>) -> PathBuf {
    if let Some(p) = explicit {
        return p.to_path_buf();
    }
    if let Ok(env_path) = env::var("LIFETCH_CONFIG") {
        let trimmed = env_path.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }
    if let Ok(exe) = env::current_exe() {
        if let Some(dir) = exe.parent() {
            let portable = dir.join("lifetch.toml");
            if portable.is_file() {
                return portable;
            }
        }
    }
    default_config_path()
}

pub fn default_config_dir() -> PathBuf {
    home_dir().join(".config").join("lifetch")
}

pub fn default_config_path() -> PathBuf {
    default_config_dir().join("config.toml")
}

pub fn user_themes_dir() -> PathBuf {
    default_config_dir().join("themes")
}

pub fn cache_dir() -> PathBuf {
    if let Ok(local_app_data) = env::var("LOCALAPPDATA") {
        if !local_app_data.trim().is_empty() {
            return PathBuf::from(local_app_data).join("lifetch").join("cache");
        }
    }
    env::temp_dir().join("lifetch").join("cache")
}

pub fn home_dir() -> PathBuf {
    if let Ok(profile) = env::var("USERPROFILE") {
        if !profile.trim().is_empty() {
            return PathBuf::from(profile);
        }
    }
    if let Ok(home) = env::var("HOME") {
        if !home.trim().is_empty() {
            return PathBuf::from(home);
        }
    }
    PathBuf::from(".")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explicit_path_takes_priority() {
        let explicit = PathBuf::from("C:\\custom\\myfetch.toml");
        assert_eq!(resolve_config_path(Some(&explicit)), explicit);
    }

    #[test]
    fn default_config_uses_xdg_style_under_home() {
        let p = default_config_path();
        assert!(p.ends_with(Path::new(".config").join("lifetch").join("config.toml")));
    }
}
