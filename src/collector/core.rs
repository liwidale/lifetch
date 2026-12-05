use std::collections::{BTreeMap, HashMap};
use std::env;
use std::mem::size_of;

use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, BOOL, LPARAM, RECT};
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, IDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE,
};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayDevicesW, EnumDisplayMonitors, EnumDisplaySettingsExW, GetMonitorInfoW, DEVMODEW,
    DISPLAY_DEVICEW, DISPLAY_DEVICE_ACTIVE, DISPLAY_DEVICE_PRIMARY_DEVICE, ENUM_CURRENT_SETTINGS,
    HDC, HMONITOR, MONITORINFOEXW,
};
use windows::Win32::NetworkManagement::IpHelper::{
    GetAdaptersAddresses, GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER, GAA_FLAG_SKIP_MULTICAST,
    IP_ADAPTER_ADDRESSES_LH,
};
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows::Win32::Networking::WinSock::{AF_INET, SOCKADDR_IN};
use windows::Win32::Storage::FileSystem::{
    GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDriveStringsW, GetVolumeInformationW,
};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::SystemInformation::{
    GetLogicalProcessorInformationEx, GetTickCount64, GlobalMemoryStatusEx, RelationProcessorCore,
    MEMORYSTATUSEX, SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX,
};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use winreg::enums::HKEY_LOCAL_MACHINE;
use winreg::RegKey;

use crate::collector::{ModuleData, ModuleLine};
use crate::config::schema::ModulesOptions;

const DRIVE_FIXED: u32 = 3;

pub fn collect_username() -> String {
    env::var("USERNAME")
        .or_else(|_| env::var("USER"))
        .unwrap_or_else(|_| "user".to_string())
}

pub fn collect_hostname() -> String {
    env::var("COMPUTERNAME")
        .or_else(|_| env::var("HOSTNAME"))
        .unwrap_or_else(|_| "windows".to_string())
}

pub fn collect_os() -> Option<ModuleData> {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let key = hklm
        .open_subkey("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion")
        .ok()?;
    let raw_product: String = key
        .get_value("ProductName")
        .unwrap_or_else(|_| "Windows".to_string());
    let display_version: String = key
        .get_value("DisplayVersion")
        .or_else(|_| key.get_value("ReleaseId"))
        .unwrap_or_default();
    let build_str: String = key.get_value("CurrentBuildNumber").unwrap_or_default();
    let build_num: u32 = build_str.parse().unwrap_or(0);
    let ubr: u32 = key.get_value("UBR").unwrap_or(0);
    let edition_id: String = key.get_value("EditionID").unwrap_or_default();

    // Windows 11 keeps "Windows 10" in Registry ProductName for compatibility.
    let product = if build_num >= 22000 && raw_product.contains("Windows 10") {
        raw_product.replace("Windows 10", "Windows 11")
    } else {
        raw_product
    };

    let arch = env::consts::ARCH.to_string();
    let mut fields = BTreeMap::new();
    fields.insert("name".into(), product.clone());
    fields.insert(
        "edition".into(),
        if edition_id.is_empty() {
            product
        } else {
            edition_id
        },
    );
    fields.insert("display_version".into(), display_version);
    fields.insert("build".into(), build_str);
    fields.insert("ubr".into(), ubr.to_string());
    fields.insert("arch".into(), arch);

    Some(ModuleData::new(
        "os",
        "OS",
        "{name}{?display_version} {display_version}{/} (Build {build}.{ubr}) {arch}",
        fields,
    ))
}

pub fn collect_host() -> Option<ModuleData> {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let key = hklm
        .open_subkey("HARDWARE\\DESCRIPTION\\System\\BIOS")
        .ok()?;
    let manufacturer = clean_oem(
        key.get_value::<String, _>("SystemManufacturer")
            .unwrap_or_default(),
    );
    let product = clean_oem(
        key.get_value::<String, _>("SystemProductName")
            .unwrap_or_default(),
    );
    let board_mfg = clean_oem(
        key.get_value::<String, _>("BaseBoardManufacturer")
            .unwrap_or_default(),
    );
    let board_prod = clean_oem(
        key.get_value::<String, _>("BaseBoardProduct")
            .unwrap_or_default(),
    );

    let display = if !product.is_empty() {
        if !manufacturer.is_empty()
            && !product
                .to_ascii_lowercase()
                .starts_with(&manufacturer.to_ascii_lowercase())
        {
            format!("{manufacturer} {product}")
        } else {
            product.clone()
        }
    } else if !board_prod.is_empty() {
        if !board_mfg.is_empty() {
            format!("{board_mfg} {board_prod}")
        } else {
            board_prod.clone()
        }
    } else {
        return None;
    };

    let mut fields = BTreeMap::new();
    fields.insert("display".into(), display);
    fields.insert("manufacturer".into(), manufacturer);
    fields.insert("product".into(), product);
    fields.insert("board".into(), board_prod);

    Some(ModuleData::new("host", "Host", "{display}", fields))
}

fn clean_oem(val: String) -> String {
    let trimmed = val.trim();
    let lower = trimmed.to_ascii_lowercase();
    if trimmed.is_empty()
        || lower.contains("to be filled by o.e.m")
        || lower == "default string"
        || lower == "system product name"
        || lower == "system manufacturer"
        || lower == "not specified"
        || lower == "none"
    {
        String::new()
    } else {
        trimmed.to_string()
    }
}

pub fn collect_kernel() -> Option<ModuleData> {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let key = hklm
        .open_subkey("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion")
        .ok()?;
    let major: u32 = key.get_value("CurrentMajorVersionNumber").unwrap_or(10);
    let minor: u32 = key.get_value("CurrentMinorVersionNumber").unwrap_or(0);
    let build: String = key
        .get_value("CurrentBuildNumber")
        .unwrap_or_else(|_| "0".into());
    let ubr: u32 = key.get_value("UBR").unwrap_or(0);

    let version = format!("WIN32_NT {major}.{minor}.{build}.{ubr}");
    let mut fields = BTreeMap::new();
    fields.insert("version".into(), version);
    fields.insert("major".into(), major.to_string());
    fields.insert("minor".into(), minor.to_string());
    fields.insert("build".into(), build);
    fields.insert("ubr".into(), ubr.to_string());

    Some(ModuleData::new("kernel", "Kernel", "{version}", fields))
}

pub fn collect_uptime() -> Option<ModuleData> {
    let ms = unsafe { GetTickCount64() };
    let total_secs = ms / 1000;
    let days = total_secs / 86400;
    let hours = (total_secs % 86400) / 3600;
    let minutes = (total_secs % 3600) / 60;

    let mut parts = Vec::new();
    if days > 0 {
        parts.push(format!("{days}d"));
    }
    if hours > 0 || days > 0 {
        parts.push(format!("{hours}h"));
    }
    parts.push(format!("{minutes}m"));
    let formatted = parts.join(" ");

    let mut fields = BTreeMap::new();
    fields.insert("days".into(), days.to_string());
    fields.insert("hours".into(), hours.to_string());
    fields.insert("minutes".into(), minutes.to_string());
    fields.insert("formatted".into(), formatted);

    Some(ModuleData::new("uptime", "Uptime", "{formatted}", fields))
}

pub fn collect_cpu() -> Option<ModuleData> {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let key = hklm
        .open_subkey("HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0")
        .ok()?;
    let raw_name: String = key
        .get_value("ProcessorNameString")
        .unwrap_or_else(|_| "Unknown CPU".into());
    let name = raw_name.split_whitespace().collect::<Vec<_>>().join(" ");
    let mhz: u32 = key.get_value("~MHz").unwrap_or(0);
    let freq_ghz = if mhz > 0 {
        format!("{:.2}", mhz as f64 / 1000.0)
    } else {
        String::new()
    };

    let threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);
    let cores = count_physical_cores().unwrap_or(threads);

    let mut fields = BTreeMap::new();
    fields.insert("name".into(), name);
    fields.insert("cores".into(), cores.to_string());
    fields.insert("threads".into(), threads.to_string());
    fields.insert("mhz".into(), mhz.to_string());
    fields.insert("freq_ghz".into(), freq_ghz);

    Some(ModuleData::new(
        "cpu",
        "CPU",
        "{name} ({cores}C/{threads}T){?freq_ghz} @ {freq_ghz} GHz{/}",
        fields,
    ))
}

fn count_physical_cores() -> Option<usize> {
    unsafe {
        let mut len = 0u32;
        let _ = GetLogicalProcessorInformationEx(RelationProcessorCore, None, &mut len);
        if len == 0 {
            return None;
        }
        let mut buf = vec![0u8; len as usize];
        let ptr = buf.as_mut_ptr() as *mut SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX;
        GetLogicalProcessorInformationEx(RelationProcessorCore, Some(ptr), &mut len).ok()?;

        let mut offset = 0usize;
        let mut count = 0usize;
        while offset < len as usize {
            let entry =
                &*(buf.as_ptr().add(offset) as *const SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX);
            if entry.Size == 0 {
                break;
            }
            count += 1;
            offset += entry.Size as usize;
        }
        if count > 0 {
            Some(count)
        } else {
            None
        }
    }
}

pub fn collect_gpu() -> Option<ModuleData> {
    let gpus = enumerate_dxgi_gpus();
    if gpus.is_empty() {
        return None;
    }

    let first = &gpus[0];
    let mut fields = BTreeMap::new();
    fields.insert("name".into(), first.name.clone());
    fields.insert("vram_gb".into(), first.vram_gb.clone());
    fields.insert("vendor".into(), first.vendor.clone());
    fields.insert("count".into(), gpus.len().to_string());

    let mut data = ModuleData::new("gpu", "GPU", "{name}{?vram_gb} ({vram_gb} GB){/}", fields);

    if gpus.len() > 1 {
        for (idx, gpu) in gpus.iter().enumerate() {
            let mut f = BTreeMap::new();
            f.insert("name".into(), gpu.name.clone());
            f.insert("vram_gb".into(), gpu.vram_gb.clone());
            f.insert("vendor".into(), gpu.vendor.clone());
            data.multi_lines.push(ModuleLine {
                label_suffix: if idx == 0 {
                    String::new()
                } else {
                    format!(" {}", idx + 1)
                },
                fields: f,
                percent: None,
            });
        }
    }

    Some(data)
}

struct GpuInfo {
    name: String,
    vram_gb: String,
    vendor: String,
}

fn enumerate_dxgi_gpus() -> Vec<GpuInfo> {
    let mut out = Vec::new();
    let mut seen = Vec::new();
    unsafe {
        let Ok(factory) = CreateDXGIFactory1::<IDXGIFactory1>() else {
            return out;
        };
        let mut idx = 0u32;
        while let Ok(adapter) = factory.EnumAdapters1(idx) {
            idx += 1;
            let Ok(desc) = adapter.GetDesc1() else {
                continue;
            };
            if (desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32) != 0 {
                continue;
            }
            let name = utf16_slice_to_string(&desc.Description);
            if name.is_empty() || seen.contains(&name) {
                continue;
            }
            seen.push(name.clone());
            let vram_bytes = desc.DedicatedVideoMemory as u64;
            let vram_gb = if vram_bytes >= 128 * 1024 * 1024 {
                format!("{:.1}", vram_bytes as f64 / (1024.0 * 1024.0 * 1024.0))
            } else {
                String::new()
            };
            let vendor = match desc.VendorId {
                0x10DE => "NVIDIA",
                0x1002 | 0x1022 => "AMD",
                0x8086 => "Intel",
                0x1414 => "Microsoft",
                _ => "Unknown",
            }
            .to_string();
            out.push(GpuInfo {
                name,
                vram_gb,
                vendor,
            });
        }
    }
    out
}

pub fn collect_memory() -> Option<ModuleData> {
    let status = query_memory_status()?;
    let total = status.ullTotalPhys as f64;
    let avail = status.ullAvailPhys as f64;
    let used = (total - avail).max(0.0);
    let pct = if total > 0.0 {
        (used / total) * 100.0
    } else {
        0.0
    };

    let mut fields = BTreeMap::new();
    fields.insert("used_gb".into(), format!("{:.2}", bytes_to_gib(used)));
    fields.insert("total_gb".into(), format!("{:.2}", bytes_to_gib(total)));
    fields.insert("free_gb".into(), format!("{:.2}", bytes_to_gib(avail)));
    fields.insert("percent".into(), format!("{:.0}", pct));

    let mut data = ModuleData::new(
        "memory",
        "Memory",
        "{used_gb} / {total_gb} GiB {bar} {percent}%",
        fields,
    );
    data.percent = Some(pct);
    Some(data)
}

pub fn collect_swap() -> Option<ModuleData> {
    let status = query_memory_status()?;
    let total_swap = status.ullTotalPageFile.saturating_sub(status.ullTotalPhys) as f64;
    if total_swap <= 0.0 {
        return None;
    }
    let avail_swap = status.ullAvailPageFile.saturating_sub(status.ullAvailPhys) as f64;
    let used_swap = (total_swap - avail_swap).clamp(0.0, total_swap);
    let pct = (used_swap / total_swap) * 100.0;

    let mut fields = BTreeMap::new();
    fields.insert("used_gb".into(), format!("{:.2}", bytes_to_gib(used_swap)));
    fields.insert(
        "total_gb".into(),
        format!("{:.2}", bytes_to_gib(total_swap)),
    );
    fields.insert("percent".into(), format!("{:.0}", pct));

    let mut data = ModuleData::new(
        "swap",
        "Swap",
        "{used_gb} / {total_gb} GiB {bar} {percent}%",
        fields,
    );
    data.percent = Some(pct);
    Some(data)
}

fn query_memory_status() -> Option<MEMORYSTATUSEX> {
    unsafe {
        let mut status = MEMORYSTATUSEX {
            dwLength: size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        GlobalMemoryStatusEx(&mut status).ok()?;
        Some(status)
    }
}

pub fn collect_disk(opts: &ModulesOptions) -> Option<ModuleData> {
    let drives = enumerate_drives(opts);
    if drives.is_empty() {
        return None;
    }

    let first = &drives[0];
    let mut data = ModuleData::new(
        "disk",
        "Disk",
        "{drive} {used_gb}/{total_gb} GiB {bar} {percent}%{?fs} [{fs}]{/}",
        first.fields.clone(),
    );
    data.percent = first.percent;
    if drives.len() > 1 {
        data.multi_lines = drives;
    }
    Some(data)
}

fn enumerate_drives(opts: &ModulesOptions) -> Vec<ModuleLine> {
    let mut lines = Vec::new();
    let mut buf = vec![0u16; 512];
    let len = unsafe { GetLogicalDriveStringsW(Some(&mut buf)) } as usize;
    if len == 0 {
        return lines;
    }

    let filter: Vec<String> = opts
        .disk_drives
        .iter()
        .map(|d| d.trim().to_ascii_uppercase())
        .collect();

    let mut start = 0usize;
    while start < len {
        let end = buf[start..len].iter().position(|&c| c == 0).unwrap_or(0) + start;
        if end == start {
            break;
        }
        let slice = &buf[start..=end];
        let drive_str = String::from_utf16_lossy(&buf[start..end]);
        start = end + 1;

        let drive_short = drive_str.trim_end_matches('\\').to_string();
        if !filter.is_empty()
            && !filter.iter().any(|f| {
                f == &drive_short.to_ascii_uppercase() || f == &drive_str.to_ascii_uppercase()
            })
        {
            continue;
        }

        let drive_type = unsafe { GetDriveTypeW(PCWSTR(slice.as_ptr())) };
        if opts.hide_virtual_disks && drive_type != DRIVE_FIXED {
            continue;
        }

        let mut free_avail = 0u64;
        let mut total_bytes = 0u64;
        let mut total_free = 0u64;
        let ok = unsafe {
            GetDiskFreeSpaceExW(
                PCWSTR(slice.as_ptr()),
                Some(&mut free_avail),
                Some(&mut total_bytes),
                Some(&mut total_free),
            )
            .is_ok()
        };
        if !ok || total_bytes == 0 {
            continue;
        }

        let mut vol_name = [0u16; 128];
        let mut fs_name = [0u16; 64];
        unsafe {
            let _ = GetVolumeInformationW(
                PCWSTR(slice.as_ptr()),
                Some(&mut vol_name),
                None,
                None,
                None,
                Some(&mut fs_name),
            );
        }

        let used_bytes = total_bytes.saturating_sub(total_free);
        let pct = (used_bytes as f64 / total_bytes as f64) * 100.0;
        let mut fields = BTreeMap::new();
        fields.insert("drive".into(), drive_short.clone());
        fields.insert("label".into(), utf16_slice_to_string(&vol_name));
        fields.insert("fs".into(), utf16_slice_to_string(&fs_name));
        fields.insert(
            "used_gb".into(),
            format!("{:.1}", bytes_to_gib(used_bytes as f64)),
        );
        fields.insert(
            "total_gb".into(),
            format!("{:.1}", bytes_to_gib(total_bytes as f64)),
        );
        fields.insert(
            "free_gb".into(),
            format!("{:.1}", bytes_to_gib(total_free as f64)),
        );
        fields.insert("percent".into(), format!("{:.0}", pct));

        lines.push(ModuleLine {
            label_suffix: format!(" ({drive_short})"),
            fields,
            percent: Some(pct),
        });
    }

    lines
}

pub fn collect_display() -> Option<ModuleData> {
    let monitors = enumerate_displays();
    if monitors.is_empty() {
        return None;
    }

    let first = &monitors[0];
    let mut data = ModuleData::new(
        "display",
        "Display",
        "{resolution}{?refresh_hz} @ {refresh_hz}Hz{/}{?scale_pct} ({scale_pct}%){/}",
        first.fields.clone(),
    );
    if monitors.len() > 1 {
        data.multi_lines = monitors;
    }
    Some(data)
}

fn enumerate_displays() -> Vec<ModuleLine> {
    let dpi_map = collect_monitor_dpi();
    let mut out = Vec::new();
    let mut dev_idx = 0u32;

    unsafe {
        loop {
            let mut dd = DISPLAY_DEVICEW {
                cb: size_of::<DISPLAY_DEVICEW>() as u32,
                ..Default::default()
            };
            if !EnumDisplayDevicesW(PCWSTR::null(), dev_idx, &mut dd, 0).as_bool() {
                break;
            }
            dev_idx += 1;

            if (dd.StateFlags & DISPLAY_DEVICE_ACTIVE) == 0 {
                continue;
            }

            let mut dm = DEVMODEW {
                dmSize: size_of::<DEVMODEW>() as u16,
                ..Default::default()
            };
            if !EnumDisplaySettingsExW(
                PCWSTR(dd.DeviceName.as_ptr()),
                ENUM_CURRENT_SETTINGS,
                &mut dm,
                windows::Win32::Graphics::Gdi::ENUM_DISPLAY_SETTINGS_FLAGS(0),
            )
            .as_bool()
            {
                continue;
            }

            let width = dm.dmPelsWidth;
            let height = dm.dmPelsHeight;
            let refresh = dm.dmDisplayFrequency;
            if width == 0 || height == 0 {
                continue;
            }

            let dev_name = utf16_slice_to_string(&dd.DeviceName);
            let scale = dpi_map.get(&dev_name).copied().unwrap_or(100);
            let primary = (dd.StateFlags & DISPLAY_DEVICE_PRIMARY_DEVICE) != 0;

            let mut fields = BTreeMap::new();
            fields.insert("resolution".into(), format!("{width}x{height}"));
            fields.insert("width".into(), width.to_string());
            fields.insert("height".into(), height.to_string());
            fields.insert(
                "refresh_hz".into(),
                if refresh > 0 {
                    refresh.to_string()
                } else {
                    String::new()
                },
            );
            fields.insert(
                "scale_pct".into(),
                if scale != 100 {
                    scale.to_string()
                } else {
                    String::new()
                },
            );
            fields.insert(
                "primary".into(),
                if primary {
                    "Primary".into()
                } else {
                    String::new()
                },
            );

            out.push(ModuleLine {
                label_suffix: if out.is_empty() {
                    String::new()
                } else {
                    format!(" {}", out.len() + 1)
                },
                fields,
                percent: None,
            });
        }
    }

    out
}

fn collect_monitor_dpi() -> HashMap<String, u32> {
    let mut map: HashMap<String, u32> = HashMap::new();
    unsafe extern "system" fn callback(
        hmon: HMONITOR,
        _hdc: HDC,
        _rect: *mut RECT,
        data: LPARAM,
    ) -> BOOL {
        let map = &mut *(data.0 as *mut HashMap<String, u32>);
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(hmon, &mut info.monitorInfo as *mut _).as_bool() {
            let name = utf16_slice_to_string(&info.szDevice);
            let mut dpi_x = 96u32;
            let mut dpi_y = 96u32;
            if GetDpiForMonitor(hmon, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y).is_ok() {
                let scale = ((dpi_x as f64 / 96.0) * 100.0).round() as u32;
                map.insert(name, scale);
            }
        }
        BOOL(1)
    }

    unsafe {
        let _ = EnumDisplayMonitors(
            HDC::default(),
            None,
            Some(callback),
            LPARAM(&mut map as *mut _ as isize),
        );
    }
    map
}

pub fn collect_shell() -> Option<ModuleData> {
    let chain = ancestor_process_names();
    let known = [
        ("pwsh", "PowerShell 7"),
        ("powershell", "Windows PowerShell"),
        ("cmd", "Command Prompt"),
        ("nu", "Nushell"),
        ("bash", "Git Bash"),
        ("zsh", "Zsh"),
        ("fish", "Fish"),
        ("elvish", "Elvish"),
    ];

    let mut found = None;
    for proc_name in &chain {
        let lower = proc_name.trim_end_matches(".exe").to_ascii_lowercase();
        for (exe, label) in known {
            if lower == exe {
                found = Some((label.to_string(), exe.to_string()));
                break;
            }
        }
        if found.is_some() {
            break;
        }
    }

    let (name, exe) = found.unwrap_or_else(|| {
        if env::var_os("PSModulePath").is_some() {
            ("PowerShell".to_string(), "powershell".to_string())
        } else {
            ("Command Prompt".to_string(), "cmd".to_string())
        }
    });

    let mut fields = BTreeMap::new();
    fields.insert("name".into(), name);
    fields.insert("exe".into(), exe);

    Some(ModuleData::new("shell", "Shell", "{name}", fields))
}

pub fn collect_terminal() -> Option<ModuleData> {
    let name = detect_terminal_name();
    let sixel = supports_sixel();
    let mut fields = BTreeMap::new();
    fields.insert("name".into(), name);
    fields.insert("truecolor".into(), "TrueColor".into());
    fields.insert(
        "sixel".into(),
        if sixel { "Sixel".into() } else { String::new() },
    );

    Some(ModuleData::new("terminal", "Terminal", "{name}", fields))
}

pub fn detect_terminal_name() -> String {
    if env::var_os("WT_SESSION").is_some() {
        return "Windows Terminal".to_string();
    }
    if env::var_os("WEZTERM_EXECUTABLE").is_some() {
        return "WezTerm".to_string();
    }
    if env::var_os("ALACRITTY_SOCKET").is_some() || env::var_os("ALACRITTY_LOG").is_some() {
        return "Alacritty".to_string();
    }
    if env::var_os("KITTY_WINDOW_ID").is_some() {
        return "Kitty".to_string();
    }
    if let Ok(tp) = env::var("TERM_PROGRAM") {
        if !tp.trim().is_empty() {
            return tp;
        }
    }
    if env::var_os("VSCODE_PID").is_some() {
        return "VS Code Terminal".to_string();
    }
    if env::var_os("ConEmuPID").is_some() {
        return "ConEmu".to_string();
    }
    let chain = ancestor_process_names();
    for proc_name in chain {
        let lower = proc_name.trim_end_matches(".exe").to_ascii_lowercase();
        match lower.as_str() {
            "windowsterminal" | "openconsole" => return "Windows Terminal".to_string(),
            "wezterm-gui" => return "WezTerm".to_string(),
            "alacritty" => return "Alacritty".to_string(),
            "mintty" => return "MinTTY".to_string(),
            "code" => return "VS Code Terminal".to_string(),
            "conhost" => return "Windows Console".to_string(),
            _ => {}
        }
    }
    "Windows Console".to_string()
}

pub fn supports_sixel() -> bool {
    if env::var_os("WT_SESSION").is_some() || env::var_os("WEZTERM_EXECUTABLE").is_some() {
        return true;
    }
    if let Ok(tp) = env::var("TERM_PROGRAM") {
        let lower = tp.to_ascii_lowercase();
        if lower.contains("wezterm") || lower.contains("mintty") || lower.contains("contour") {
            return true;
        }
    }
    false
}

fn ancestor_process_names() -> Vec<String> {
    let mut map: HashMap<u32, (u32, String)> = HashMap::new();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return Vec::new();
        };
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        if Process32FirstW(snap, &mut entry).is_ok() {
            loop {
                let name = utf16_slice_to_string(&entry.szExeFile);
                map.insert(entry.th32ProcessID, (entry.th32ParentProcessID, name));
                if Process32NextW(snap, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
    }

    let mut out = Vec::new();
    let mut current = std::process::id();
    for _ in 0..10 {
        let Some((ppid, _)) = map.get(&current) else {
            break;
        };
        if *ppid == 0 || *ppid == current {
            break;
        }
        if let Some((_, pname)) = map.get(ppid) {
            out.push(pname.clone());
        }
        current = *ppid;
    }
    out
}

pub fn collect_battery() -> Option<ModuleData> {
    let mut sps = SYSTEM_POWER_STATUS::default();
    unsafe {
        GetSystemPowerStatus(&mut sps).ok()?;
    }
    // 128 indicates no system battery, 255 indicates unknown status.
    if (sps.BatteryFlag & 128) != 0 || sps.BatteryLifePercent == 255 {
        return None;
    }
    let pct = sps.BatteryLifePercent as f64;
    let status = if (sps.BatteryFlag & 8) != 0 {
        "Charging"
    } else if sps.ACLineStatus == 1 {
        "AC Connected"
    } else {
        "Discharging"
    };
    let remaining = if sps.BatteryLifeTime != u32::MAX && sps.BatteryLifeTime > 0 {
        let hrs = sps.BatteryLifeTime / 3600;
        let mins = (sps.BatteryLifeTime % 3600) / 60;
        format!("{hrs}h {mins}m")
    } else {
        String::new()
    };

    let mut fields = BTreeMap::new();
    fields.insert("percent".into(), format!("{:.0}", pct));
    fields.insert("status".into(), status.to_string());
    fields.insert("remaining".into(), remaining);

    let mut data = ModuleData::new(
        "battery",
        "Battery",
        "{percent}% {bar} ({status}{?remaining}, {remaining}{/})",
        fields,
    );
    data.percent = Some(pct);
    Some(data)
}

pub fn collect_local_ip() -> Option<ModuleData> {
    let adapters = list_ipv4_adapters();
    let chosen = adapters
        .iter()
        .find(|a| !a.is_virtual)
        .or_else(|| adapters.first())?;

    let mut fields = BTreeMap::new();
    fields.insert("ip".into(), chosen.ip.clone());
    fields.insert("interface".into(), chosen.name.clone());

    Some(ModuleData::new(
        "local_ip",
        "Local IP",
        "{ip} ({interface})",
        fields,
    ))
}

pub struct AdapterEntry {
    pub name: String,
    pub description: String,
    pub ip: String,
    pub if_type: u32,
    pub is_virtual: bool,
}

pub fn list_ipv4_adapters() -> Vec<AdapterEntry> {
    let mut out = Vec::new();
    let flags = GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER;
    let mut buf_len = 16384u32;
    let mut buf = vec![0u8; buf_len as usize];

    unsafe {
        let mut res = GetAdaptersAddresses(
            AF_INET.0 as u32,
            flags,
            None,
            Some(buf.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH),
            &mut buf_len,
        );
        if res == 111 {
            buf.resize(buf_len as usize, 0);
            res = GetAdaptersAddresses(
                AF_INET.0 as u32,
                flags,
                None,
                Some(buf.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH),
                &mut buf_len,
            );
        }
        if res != 0 {
            return out;
        }

        let mut curr = buf.as_ptr() as *const IP_ADAPTER_ADDRESSES_LH;
        while !curr.is_null() {
            let adapter = &*curr;
            if adapter.OperStatus == IfOperStatusUp && adapter.IfType != 24 {
                let name = pwstr_to_string(adapter.FriendlyName.0);
                let description = pwstr_to_string(adapter.Description.0);
                let lower = format!("{} {}", name, description).to_ascii_lowercase();
                let is_virtual = lower.contains("vethernet")
                    || lower.contains("virtual")
                    || lower.contains("vmware")
                    || lower.contains("vbox")
                    || lower.contains("hyper-v")
                    || lower.contains("wsl")
                    || lower.contains("loopback");

                let mut unicast = adapter.FirstUnicastAddress;
                while !unicast.is_null() {
                    let ua = &*unicast;
                    let sa = ua.Address.lpSockaddr;
                    if !sa.is_null() && (*sa).sa_family == AF_INET {
                        let sin = &*(sa as *const SOCKADDR_IN);
                        let bytes = sin.sin_addr.S_un.S_addr.to_ne_bytes();
                        let ip = format!("{}.{}.{}.{}", bytes[0], bytes[1], bytes[2], bytes[3]);
                        if !ip.starts_with("127.") && !ip.starts_with("169.254.") {
                            out.push(AdapterEntry {
                                name: name.clone(),
                                description: description.clone(),
                                ip,
                                if_type: adapter.IfType,
                                is_virtual,
                            });
                            break;
                        }
                    }
                    unicast = ua.Next;
                }
            }
            curr = adapter.Next;
        }
    }
    out
}

pub fn utf16_slice_to_string(slice: &[u16]) -> String {
    let end = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
    String::from_utf16_lossy(&slice[..end]).trim().to_string()
}

pub unsafe fn pwstr_to_string(ptr: *const u16) -> String {
    if ptr.is_null() {
        return String::new();
    }
    let mut len = 0usize;
    while *ptr.add(len) != 0 {
        len += 1;
        if len > 4096 {
            break;
        }
    }
    String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len))
        .trim()
        .to_string()
}

fn bytes_to_gib(bytes: f64) -> f64 {
    bytes / (1024.0 * 1024.0 * 1024.0)
}
