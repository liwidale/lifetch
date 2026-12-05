use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::config::paths;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CacheEntry {
    timestamp_unix: u64,
    ttl_secs: u64,
    data: Value,
}

#[derive(Debug, Clone)]
pub struct DiskCache {
    dir: PathBuf,
    enabled: bool,
}

impl DiskCache {
    pub fn new(enabled: bool) -> Self {
        Self {
            dir: paths::cache_dir(),
            enabled,
        }
    }

    #[cfg(test)]
    pub fn with_dir(dir: PathBuf, enabled: bool) -> Self {
        Self { dir, enabled }
    }

    pub fn get_valid(&self, key: &str, ttl_secs: u64) -> Option<Value> {
        if !self.enabled || ttl_secs == 0 {
            return None;
        }
        let entry = self.read_entry(key)?;
        let now = now_unix();
        let effective_ttl = if ttl_secs > 0 {
            ttl_secs
        } else {
            entry.ttl_secs
        };
        if now.saturating_sub(entry.timestamp_unix) <= effective_ttl {
            Some(entry.data)
        } else {
            None
        }
    }

    pub fn get_stale(&self, key: &str) -> Option<Value> {
        if !self.enabled {
            return None;
        }
        self.read_entry(key).map(|e| e.data)
    }

    pub fn set(&self, key: &str, ttl_secs: u64, data: &Value) {
        if !self.enabled || ttl_secs == 0 {
            return;
        }
        if fs::create_dir_all(&self.dir).is_err() {
            return;
        }
        let entry = CacheEntry {
            timestamp_unix: now_unix(),
            ttl_secs,
            data: data.clone(),
        };
        if let Ok(payload) = serde_json::to_string(&entry) {
            let target = self.entry_path(key);
            let tmp = target.with_extension("json.tmp");
            if fs::write(&tmp, payload).is_ok() {
                let _ = fs::rename(&tmp, &target);
            }
        }
    }

    fn read_entry(&self, key: &str) -> Option<CacheEntry> {
        let path = self.entry_path(key);
        let raw = fs::read_to_string(path).ok()?;
        serde_json::from_str(&raw).ok()
    }

    fn entry_path(&self, key: &str) -> PathBuf {
        self.dir.join(format!("{}.json", sanitize_key(key)))
    }
}

fn sanitize_key(key: &str) -> String {
    let mut out = String::with_capacity(key.len());
    for ch in key.chars() {
        if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
            out.push(ch);
        } else {
            out.push('_');
        }
    }
    if out.is_empty() {
        "item".to_string()
    } else {
        out
    }
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::path::Path;

    #[test]
    fn cache_stores_and_reads_within_ttl() {
        let dir = std::env::temp_dir().join("lifetch_test_cache_valid");
        let _ = fs::remove_dir_all(&dir);
        let cache = DiskCache::with_dir(dir.clone(), true);
        cache.set("packages", 60, &json!({"total": 42}));
        let hit = cache.get_valid("packages", 60).expect("cache hit");
        assert_eq!(hit["total"], 42);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn disabled_cache_returns_none() {
        let dir = std::env::temp_dir().join("lifetch_test_cache_disabled");
        let _ = fs::remove_dir_all(&dir);
        let cache = DiskCache::with_dir(dir.clone(), true);
        cache.set("weather", 60, &json!({"temp": "20C"}));
        let fresh = DiskCache::with_dir(dir.clone(), false);
        assert!(fresh.get_valid("weather", 60).is_none());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn expired_entry_misses_valid_but_hits_stale() {
        let dir = std::env::temp_dir().join("lifetch_test_cache_expired");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let expired = CacheEntry {
            timestamp_unix: 1,
            ttl_secs: 10,
            data: json!({"ip": "1.2.3.4"}),
        };
        let path = Path::new(&dir).join("public_ip.json");
        fs::write(&path, serde_json::to_string(&expired).unwrap()).unwrap();
        let cache = DiskCache::with_dir(dir.clone(), true);
        assert!(cache.get_valid("public_ip", 10).is_none());
        assert_eq!(cache.get_stale("public_ip").unwrap()["ip"], "1.2.3.4");
        let _ = fs::remove_dir_all(&dir);
    }
}
