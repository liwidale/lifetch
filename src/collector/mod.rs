pub mod core;
pub mod custom;
pub mod dynamic;
pub mod http;
pub mod media_env;
pub mod net_dev;
pub mod packages;
pub mod sensors;

use std::collections::{BTreeMap, HashSet};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::cache::DiskCache;
use crate::config::schema::{Config, CustomModuleConfig, ModulesOptions};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModuleLine {
    pub label_suffix: String,
    pub fields: BTreeMap<String, String>,
    pub percent: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModuleData {
    pub id: String,
    pub default_label: String,
    pub default_format: String,
    pub fields: BTreeMap<String, String>,
    pub percent: Option<f64>,
    pub multi_lines: Vec<ModuleLine>,
}

impl ModuleData {
    pub fn new(
        id: &str,
        default_label: &str,
        default_format: &str,
        fields: BTreeMap<String, String>,
    ) -> Self {
        Self {
            id: id.to_string(),
            default_label: default_label.to_string(),
            default_format: default_format.to_string(),
            fields,
            percent: None,
            multi_lines: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CacheStatus {
    Miss,
    Hit,
    StaleFallback,
    Disabled,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CollectStatus {
    Ok,
    Hidden,
    Timeout,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CollectedModule {
    pub id: String,
    pub data: Option<ModuleData>,
    pub duration_ms: f64,
    pub cache_status: CacheStatus,
    pub status: CollectStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CollectionResult {
    pub username: String,
    pub hostname: String,
    pub modules: BTreeMap<String, CollectedModule>,
    pub total_ms: f64,
}

#[derive(Debug, Clone, Copy)]
pub struct BuiltinModuleInfo {
    pub id: &'static str,
    pub category: &'static str,
    pub description: &'static str,
    pub default_ttl_secs: u64,
    pub is_network: bool,
}

pub const BUILTIN_MODULES: &[BuiltinModuleInfo] = &[
    BuiltinModuleInfo {
        id: "os",
        category: "core",
        description: "Windows edition, display version, build and architecture",
        default_ttl_secs: 0,
        is_network: false,
    },
    BuiltinModuleInfo {
        id: "host",
        category: "core",
        description: "System model or motherboard identifier",
        default_ttl_secs: 0,
        is_network: false,
    },
    BuiltinModuleInfo {
        id: "kernel",
        category: "core",
        description: "Windows NT kernel version",
        default_ttl_secs: 0,
        is_network: false,
    },
    BuiltinModuleInfo {
        id: "uptime",
        category: "core",
        description: "Time elapsed since last boot",
        default_ttl_secs: 0,
        is_network: false,
    },
    BuiltinModuleInfo {
        id: "cpu",
        category: "core",
        description: "Processor model, physical cores, threads and base frequency",
        default_ttl_secs: 0,
        is_network: false,
    },
    BuiltinModuleInfo {
        id: "gpu",
        category: "core",
        description: "DXGI display adapters and dedicated VRAM",
        default_ttl_secs: 0,
        is_network: false,
    },
    BuiltinModuleInfo {
        id: "memory",
        category: "core",
        description: "Physical RAM usage and progress bar",
        default_ttl_secs: 0,
        is_network: false,
    },
    BuiltinModuleInfo {
        id: "swap",
        category: "core",
        description: "Windows pagefile usage and progress bar",
        default_ttl_secs: 0,
        is_network: false,
    },
    BuiltinModuleInfo {
        id: "disk",
        category: "core",
        description: "Fixed volume capacities, usage bars and filesystem",
        default_ttl_secs: 0,
        is_network: false,
    },
    BuiltinModuleInfo {
        id: "display",
        category: "core",
        description: "Active monitors, resolutions, refresh rates and DPI scale",
        default_ttl_secs: 0,
        is_network: false,
    },
    BuiltinModuleInfo {
        id: "shell",
        category: "core",
        description: "Parent shell process (PowerShell, cmd, Git Bash, Nushell)",
        default_ttl_secs: 0,
        is_network: false,
    },
    BuiltinModuleInfo {
        id: "terminal",
        category: "core",
        description: "Host terminal emulator and capability flags",
        default_ttl_secs: 0,
        is_network: false,
    },
    BuiltinModuleInfo {
        id: "battery",
        category: "core",
        description: "Battery charge level and power status (hidden on desktops)",
        default_ttl_secs: 0,
        is_network: false,
    },
    BuiltinModuleInfo {
        id: "local_ip",
        category: "core",
        description: "Active IPv4 network interface address",
        default_ttl_secs: 0,
        is_network: false,
    },
    BuiltinModuleInfo {
        id: "colors",
        category: "core",
        description: "Rendered color palette swatches",
        default_ttl_secs: 0,
        is_network: false,
    },
    BuiltinModuleInfo {
        id: "packages",
        category: "packages",
        description: "Installed counts across Windows apps, Scoop and Chocolatey",
        default_ttl_secs: 600,
        is_network: false,
    },
    BuiltinModuleInfo {
        id: "media",
        category: "media",
        description: "Currently playing media via Windows SMTC",
        default_ttl_secs: 0,
        is_network: false,
    },
    BuiltinModuleInfo {
        id: "win_theme",
        category: "media",
        description: "Windows Light/Dark mode and live DWM accent color",
        default_ttl_secs: 0,
        is_network: false,
    },
    BuiltinModuleInfo {
        id: "wallpaper",
        category: "media",
        description: "Active desktop wallpaper filename and path",
        default_ttl_secs: 0,
        is_network: false,
    },
    BuiltinModuleInfo {
        id: "keyboard",
        category: "media",
        description: "Active keyboard input layout",
        default_ttl_secs: 0,
        is_network: false,
    },
    BuiltinModuleInfo {
        id: "gpu_temp",
        category: "sensors",
        description: "NVIDIA GPU temperature, load, fan and power via NVML",
        default_ttl_secs: 0,
        is_network: false,
    },
    BuiltinModuleInfo {
        id: "cpu_temp",
        category: "sensors",
        description: "ACPI thermal zone temperature when exposed by firmware",
        default_ttl_secs: 0,
        is_network: false,
    },
    BuiltinModuleInfo {
        id: "power_plan",
        category: "sensors",
        description: "Active Windows power scheme",
        default_ttl_secs: 0,
        is_network: false,
    },
    BuiltinModuleInfo {
        id: "bios",
        category: "sensors",
        description: "BIOS vendor, version, Secure Boot and TPM status",
        default_ttl_secs: 3600,
        is_network: false,
    },
    BuiltinModuleInfo {
        id: "wifi",
        category: "network",
        description: "Connected wireless SSID, signal strength and link speed",
        default_ttl_secs: 0,
        is_network: false,
    },
    BuiltinModuleInfo {
        id: "vpn",
        category: "network",
        description: "Active VPN or tunnel network adapter",
        default_ttl_secs: 0,
        is_network: false,
    },
    BuiltinModuleInfo {
        id: "public_ip",
        category: "network",
        description: "External IP address and geolocation (cached)",
        default_ttl_secs: 900,
        is_network: true,
    },
    BuiltinModuleInfo {
        id: "wsl",
        category: "dev",
        description: "Installed WSL distributions from Windows Registry",
        default_ttl_secs: 300,
        is_network: false,
    },
    BuiltinModuleInfo {
        id: "docker",
        category: "dev",
        description: "Docker Desktop daemon status and active container count",
        default_ttl_secs: 60,
        is_network: false,
    },
    BuiltinModuleInfo {
        id: "weather",
        category: "dynamic",
        description: "Current weather conditions via wttr.in (cached)",
        default_ttl_secs: 900,
        is_network: true,
    },
    BuiltinModuleInfo {
        id: "quote",
        category: "dynamic",
        description: "Configured daily quote or banner text",
        default_ttl_secs: 0,
        is_network: false,
    },
    BuiltinModuleInfo {
        id: "countdown",
        category: "dynamic",
        description: "Days remaining until a configured target date",
        default_ttl_secs: 0,
        is_network: false,
    },
    BuiltinModuleInfo {
        id: "git",
        category: "dynamic",
        description: "Current Git repository name, branch and dirty file count",
        default_ttl_secs: 0,
        is_network: false,
    },
];

pub fn module_info(id: &str) -> Option<&'static BuiltinModuleInfo> {
    BUILTIN_MODULES.iter().find(|m| m.id == id)
}

pub fn collect_all(config: &Config, fresh: bool) -> CollectionResult {
    let start_total = Instant::now();
    let cache = DiskCache::new(config.general.cache_enabled && !fresh);

    let mut targets: Vec<(String, u64, u64)> = Vec::new();
    let mut seen = HashSet::new();

    for section in &config.sections {
        for entry in &section.modules {
            let spec = entry.to_spec();
            if !spec.enabled || spec.module_type == "colors" {
                continue;
            }
            if !seen.insert(spec.module_type.clone()) {
                continue;
            }
            let (default_ttl, is_net) = resolve_defaults(&spec.module_type, &config.custom_modules);
            let ttl = spec.cache_ttl_secs.unwrap_or(default_ttl);
            let default_to = if is_net {
                config.general.network_timeout_ms
            } else {
                config.general.default_timeout_ms
            };
            let timeout = spec.timeout_ms.unwrap_or(default_to);
            targets.push((spec.module_type, ttl, timeout));
        }
    }

    let mut results = BTreeMap::new();
    let mut pending = Vec::new();

    for (id, ttl, timeout) in targets {
        let t0 = Instant::now();
        if let Some(cached_val) = cache.get_valid(&id, ttl) {
            if let Ok(data) = serde_json::from_value::<ModuleData>(cached_val) {
                results.insert(
                    id.clone(),
                    CollectedModule {
                        id,
                        data: Some(data),
                        duration_ms: t0.elapsed().as_secs_f64() * 1000.0,
                        cache_status: CacheStatus::Hit,
                        status: CollectStatus::Ok,
                    },
                );
                continue;
            }
        }
        pending.push((id, ttl, timeout));
    }

    let mut receivers = Vec::with_capacity(pending.len());
    for (id, ttl, timeout) in pending {
        let (tx, rx) = mpsc::channel();
        let opts = config.modules_config.clone();
        let customs = config.custom_modules.clone();
        let id_clone = id.clone();

        thread::spawn(move || {
            let t0 = Instant::now();
            let outcome = run_single_module(&id_clone, &opts, &customs, timeout);
            let elapsed = t0.elapsed().as_secs_f64() * 1000.0;
            let _ = tx.send((outcome, elapsed));
        });

        receivers.push((id, ttl, Instant::now() + Duration::from_millis(timeout), rx));
    }

    for (id, ttl, deadline, rx) in receivers {
        let wait = deadline.saturating_duration_since(Instant::now());
        match rx.recv_timeout(wait) {
            Ok((Some(data), elapsed)) => {
                if ttl > 0 {
                    if let Ok(val) = serde_json::to_value(&data) {
                        cache.set(&id, ttl, &val);
                    }
                }
                results.insert(
                    id.clone(),
                    CollectedModule {
                        id,
                        data: Some(data),
                        duration_ms: elapsed,
                        cache_status: if config.general.cache_enabled && !fresh {
                            CacheStatus::Miss
                        } else {
                            CacheStatus::Disabled
                        },
                        status: CollectStatus::Ok,
                    },
                );
            }
            Ok((None, elapsed)) => {
                let status = if module_info(&id).is_some() || id.starts_with("custom:") {
                    CollectStatus::Hidden
                } else {
                    CollectStatus::Unknown
                };
                results.insert(
                    id.clone(),
                    CollectedModule {
                        id,
                        data: None,
                        duration_ms: elapsed,
                        cache_status: CacheStatus::Miss,
                        status,
                    },
                );
            }
            Err(_) => {
                if let Some(stale) = cache.get_stale(&id) {
                    if let Ok(data) = serde_json::from_value::<ModuleData>(stale) {
                        results.insert(
                            id.clone(),
                            CollectedModule {
                                id,
                                data: Some(data),
                                duration_ms: start_total.elapsed().as_secs_f64() * 1000.0,
                                cache_status: CacheStatus::StaleFallback,
                                status: CollectStatus::Timeout,
                            },
                        );
                        continue;
                    }
                }
                results.insert(
                    id.clone(),
                    CollectedModule {
                        id,
                        data: None,
                        duration_ms: start_total.elapsed().as_secs_f64() * 1000.0,
                        cache_status: CacheStatus::Miss,
                        status: CollectStatus::Timeout,
                    },
                );
            }
        }
    }

    CollectionResult {
        username: core::collect_username(),
        hostname: core::collect_hostname(),
        modules: results,
        total_ms: start_total.elapsed().as_secs_f64() * 1000.0,
    }
}

fn resolve_defaults(id: &str, customs: &[CustomModuleConfig]) -> (u64, bool) {
    if let Some(cid) = id.strip_prefix("custom:") {
        if let Some(c) = customs.iter().find(|c| c.id == cid) {
            return (c.cache_ttl_secs, false);
        }
    }
    if let Some(info) = module_info(id) {
        (info.default_ttl_secs, info.is_network)
    } else {
        (0, false)
    }
}

fn run_single_module(
    id: &str,
    opts: &ModulesOptions,
    customs: &[CustomModuleConfig],
    timeout_ms: u64,
) -> Option<ModuleData> {
    if let Some(cid) = id.strip_prefix("custom:") {
        let spec = customs.iter().find(|c| c.id == cid)?;
        return custom::collect_custom(spec);
    }

    match id {
        "os" => core::collect_os(),
        "host" => core::collect_host(),
        "kernel" => core::collect_kernel(),
        "uptime" => core::collect_uptime(),
        "cpu" => core::collect_cpu(),
        "gpu" => core::collect_gpu(),
        "memory" => core::collect_memory(),
        "swap" => core::collect_swap(),
        "disk" => core::collect_disk(opts),
        "display" => core::collect_display(),
        "shell" => core::collect_shell(),
        "terminal" => core::collect_terminal(),
        "battery" => core::collect_battery(),
        "local_ip" => core::collect_local_ip(),
        "packages" => packages::collect_packages(),
        "media" => media_env::collect_media(),
        "win_theme" => media_env::collect_win_theme(),
        "wallpaper" => media_env::collect_wallpaper(),
        "keyboard" => media_env::collect_keyboard(),
        "gpu_temp" => sensors::collect_gpu_temp(),
        "cpu_temp" => sensors::collect_cpu_temp(),
        "power_plan" => sensors::collect_power_plan(),
        "bios" => sensors::collect_bios(),
        "wifi" => net_dev::collect_wifi(),
        "vpn" => net_dev::collect_vpn(),
        "public_ip" => net_dev::collect_public_ip(timeout_ms),
        "wsl" => net_dev::collect_wsl(),
        "docker" => net_dev::collect_docker(),
        "weather" => dynamic::collect_weather(opts, timeout_ms),
        "quote" => dynamic::collect_quote(opts),
        "countdown" => dynamic::collect_countdown(opts),
        "git" => dynamic::collect_git(),
        _ => None,
    }
}
