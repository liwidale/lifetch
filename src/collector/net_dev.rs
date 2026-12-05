use std::collections::BTreeMap;
use std::ffi::c_void;
use std::path::Path;
use std::process::Command;
use std::ptr;

use windows::Win32::Foundation::HANDLE;
use windows::Win32::NetworkManagement::WiFi::{
    wlan_interface_state_connected, wlan_intf_opcode_current_connection, WlanCloseHandle,
    WlanEnumInterfaces, WlanFreeMemory, WlanOpenHandle, WlanQueryInterface,
    WLAN_CONNECTION_ATTRIBUTES, WLAN_INTERFACE_INFO_LIST,
};
use winreg::enums::HKEY_CURRENT_USER;
use winreg::RegKey;

use crate::collector::core::list_ipv4_adapters;
use crate::collector::http::http_get;
use crate::collector::ModuleData;

pub fn collect_wifi() -> Option<ModuleData> {
    unsafe {
        let mut negotiated = 0u32;
        let mut client = HANDLE::default();
        if WlanOpenHandle(2, None, &mut negotiated, &mut client) != 0 {
            return None;
        }

        let mut list_ptr: *mut WLAN_INTERFACE_INFO_LIST = ptr::null_mut();
        let enum_res = WlanEnumInterfaces(client, None, &mut list_ptr);
        if enum_res != 0 || list_ptr.is_null() {
            let _ = WlanCloseHandle(client, None);
            return None;
        }

        let count = (*list_ptr).dwNumberOfItems as usize;
        let first_ptr = (*list_ptr).InterfaceInfo.as_ptr();
        let mut found = None;

        for i in 0..count {
            let iface = &*first_ptr.add(i);
            if iface.isState != wlan_interface_state_connected {
                continue;
            }
            let mut data_size = 0u32;
            let mut data_ptr: *mut c_void = ptr::null_mut();
            let qres = WlanQueryInterface(
                client,
                &iface.InterfaceGuid,
                wlan_intf_opcode_current_connection,
                None,
                &mut data_size,
                &mut data_ptr,
                None,
            );
            if qres == 0 && !data_ptr.is_null() {
                let attrs = &*(data_ptr as *const WLAN_CONNECTION_ATTRIBUTES);
                let assoc = &attrs.wlanAssociationAttributes;
                let ssid_len = (assoc.dot11Ssid.uSSIDLength as usize).min(32);
                let ssid = String::from_utf8_lossy(&assoc.dot11Ssid.ucSSID[..ssid_len]).to_string();
                let signal = assoc.wlanSignalQuality;
                let rx_mbps = assoc.ulRxRate / 1000;
                WlanFreeMemory(data_ptr);

                if !ssid.is_empty() {
                    let mut fields = BTreeMap::new();
                    fields.insert("ssid".into(), ssid);
                    fields.insert("signal_pct".into(), signal.to_string());
                    fields.insert(
                        "speed_mbps".into(),
                        if rx_mbps > 0 {
                            rx_mbps.to_string()
                        } else {
                            String::new()
                        },
                    );
                    found = Some(ModuleData::new(
                        "wifi",
                        "Wi-Fi",
                        "{ssid} ({signal_pct}%{?speed_mbps}, {speed_mbps} Mbps{/})",
                        fields,
                    ));
                    break;
                }
            }
        }

        WlanFreeMemory(list_ptr as *mut c_void);
        let _ = WlanCloseHandle(client, None);
        found
    }
}

pub fn collect_vpn() -> Option<ModuleData> {
    let keywords = [
        "wireguard",
        "tailscale",
        "openvpn",
        "wintun",
        "tap-windows",
        "nordlynx",
        "mullvad",
        "proton",
        "cisco",
        "zerotier",
        "cloudflare",
        "warp",
        "vpn",
    ];
    let adapters = list_ipv4_adapters();
    for adapter in adapters {
        let combined = format!("{} {}", adapter.name, adapter.description).to_ascii_lowercase();
        let is_tunnel = adapter.if_type == 131 || adapter.if_type == 23 || adapter.if_type == 53;
        if is_tunnel || keywords.iter().any(|k| combined.contains(k)) {
            let mut fields = BTreeMap::new();
            fields.insert("name".into(), adapter.name);
            fields.insert("ip".into(), adapter.ip);
            fields.insert("status".into(), "Connected".into());
            return Some(ModuleData::new("vpn", "VPN", "{name} ({ip})", fields));
        }
    }
    None
}

pub fn collect_public_ip(timeout_ms: u64) -> Option<ModuleData> {
    let body = http_get("https://ipinfo.io/json", timeout_ms as i32)
        .or_else(|| http_get("https://api.ipify.org?format=json", timeout_ms as i32))?;
    let val: serde_json::Value = serde_json::from_str(&body).ok()?;
    let ip = val.get("ip")?.as_str()?.trim().to_string();
    if ip.is_empty() {
        return None;
    }
    let city = val
        .get("city")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let country = val
        .get("country")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let location = match (city.is_empty(), country.is_empty()) {
        (false, false) => format!("{city}, {country}"),
        (false, true) => city.clone(),
        (true, false) => country.clone(),
        (true, true) => String::new(),
    };

    let mut fields = BTreeMap::new();
    fields.insert("ip".into(), ip);
    fields.insert("city".into(), city);
    fields.insert("country".into(), country);
    fields.insert("location".into(), location);

    Some(ModuleData::new(
        "public_ip",
        "Public IP",
        "{ip}{?location} ({location}){/}",
        fields,
    ))
}

pub fn list_wsl_distros() -> Vec<String> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let Ok(lxss) = hkcu.open_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Lxss") else {
        return Vec::new();
    };
    let default_guid: String = lxss.get_value("DefaultDistribution").unwrap_or_default();
    let mut distros = Vec::new();
    for key_name in lxss.enum_keys().filter_map(|k| k.ok()) {
        let Ok(sub) = lxss.open_subkey(&key_name) else {
            continue;
        };
        if let Ok(name) = sub.get_value::<String, _>("DistributionName") {
            let trimmed = name.trim();
            if !trimmed.is_empty() {
                if key_name.eq_ignore_ascii_case(&default_guid) {
                    distros.push(format!("{trimmed}*"));
                } else {
                    distros.push(trimmed.to_string());
                }
            }
        }
    }
    distros
}

pub fn collect_wsl() -> Option<ModuleData> {
    let distros = list_wsl_distros();
    if distros.is_empty() {
        return None;
    }
    let mut fields = BTreeMap::new();
    fields.insert("distros".into(), distros.join(", "));
    fields.insert("count".into(), distros.len().to_string());

    Some(ModuleData::new("wsl", "WSL", "{distros}", fields))
}

pub fn docker_pipe_running() -> bool {
    Path::new("\\\\.\\pipe\\docker_engine").exists()
}

pub fn collect_docker() -> Option<ModuleData> {
    let running = docker_pipe_running();
    if !running {
        return None;
    }
    let count = Command::new("docker")
        .args(["ps", "-q"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| {
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .filter(|l| !l.trim().is_empty())
                .count()
        });

    let mut fields = BTreeMap::new();
    fields.insert("status".into(), "Running".into());
    fields.insert(
        "containers".into(),
        count.map(|c| c.to_string()).unwrap_or_default(),
    );

    Some(ModuleData::new(
        "docker",
        "Docker",
        "{status}{?containers} ({containers} active){/}",
        fields,
    ))
}
