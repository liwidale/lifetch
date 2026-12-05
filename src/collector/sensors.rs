use std::collections::BTreeMap;
use std::ffi::c_void;
use std::process::Command;
use std::ptr;

use libloading::{Library, Symbol};
use windows::core::GUID;
use windows::Win32::Foundation::{LocalFree, HLOCAL};
use windows::Win32::System::Power::{PowerGetActiveScheme, PowerReadFriendlyName};
use winreg::enums::HKEY_LOCAL_MACHINE;
use winreg::RegKey;

use crate::collector::core::utf16_slice_to_string;
use crate::collector::ModuleData;

#[repr(C)]
struct NvmlUtilization {
    gpu: u32,
    memory: u32,
}

pub fn nvml_available() -> bool {
    unsafe { Library::new("nvml.dll").is_ok() }
}

pub fn collect_gpu_temp() -> Option<ModuleData> {
    unsafe {
        let lib = Library::new("nvml.dll").ok()?;
        let init: Symbol<unsafe extern "C" fn() -> i32> = lib.get(b"nvmlInit_v2\0").ok()?;
        let shutdown: Symbol<unsafe extern "C" fn() -> i32> = lib.get(b"nvmlShutdown\0").ok()?;
        let get_handle: Symbol<unsafe extern "C" fn(u32, *mut *mut c_void) -> i32> =
            lib.get(b"nvmlDeviceGetHandleByIndex_v2\0").ok()?;
        let get_temp: Symbol<unsafe extern "C" fn(*mut c_void, u32, *mut u32) -> i32> =
            lib.get(b"nvmlDeviceGetTemperature\0").ok()?;

        if init() != 0 {
            return None;
        }

        let mut device: *mut c_void = ptr::null_mut();
        let res = if get_handle(0, &mut device) == 0 && !device.is_null() {
            let mut temp = 0u32;
            if get_temp(device, 0, &mut temp) == 0 {
                let mut fields = BTreeMap::new();
                fields.insert("temp_c".into(), temp.to_string());

                if let Ok(get_fan) = lib.get::<unsafe extern "C" fn(*mut c_void, *mut u32) -> i32>(
                    b"nvmlDeviceGetFanSpeed\0",
                ) {
                    let mut fan = 0u32;
                    if get_fan(device, &mut fan) == 0 {
                        fields.insert("fan_pct".into(), fan.to_string());
                    }
                }
                if let Ok(get_util) =
                    lib.get::<unsafe extern "C" fn(*mut c_void, *mut NvmlUtilization) -> i32>(
                        b"nvmlDeviceGetUtilizationRates\0",
                    )
                {
                    let mut util = NvmlUtilization { gpu: 0, memory: 0 };
                    if get_util(device, &mut util) == 0 {
                        fields.insert("util_pct".into(), util.gpu.to_string());
                    }
                }
                if let Ok(get_pwr) = lib.get::<unsafe extern "C" fn(*mut c_void, *mut u32) -> i32>(
                    b"nvmlDeviceGetPowerUsage\0",
                ) {
                    let mut mw = 0u32;
                    if get_pwr(device, &mut mw) == 0 && mw > 0 {
                        fields.insert("power_w".into(), format!("{:.0}", mw as f64 / 1000.0));
                    }
                }

                Some(ModuleData::new(
                    "gpu_temp",
                    "GPU Sensor",
                    "{temp_c}°C{?util_pct} · {util_pct}% load{/}{?fan_pct} · Fan {fan_pct}%{/}{?power_w} · {power_w}W{/}",
                    fields,
                ))
            } else {
                None
            }
        } else {
            None
        };

        let _ = shutdown();
        res
    }
}

pub fn collect_cpu_temp() -> Option<ModuleData> {
    let output = Command::new("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "(Get-CimInstance -Namespace root/wmi -ClassName MSAcpi_ThermalZoneTemperature -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty CurrentTemperature)",
        ])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let raw = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let tenths_kelvin: f64 = raw.parse().ok()?;
    let celsius = (tenths_kelvin / 10.0) - 273.15;
    if !(0.0..=125.0).contains(&celsius) {
        return None;
    }

    let mut fields = BTreeMap::new();
    fields.insert("temp_c".into(), format!("{:.1}", celsius));
    Some(ModuleData::new(
        "cpu_temp",
        "CPU Temp",
        "{temp_c}°C",
        fields,
    ))
}

pub fn collect_power_plan() -> Option<ModuleData> {
    unsafe {
        let mut scheme_ptr: *mut GUID = ptr::null_mut();
        if PowerGetActiveScheme(None, &mut scheme_ptr).0 != 0 || scheme_ptr.is_null() {
            return None;
        }
        let scheme = *scheme_ptr;
        let _ = LocalFree(HLOCAL(scheme_ptr as *mut c_void));

        let mut size = 0u32;
        let _ = PowerReadFriendlyName(None, Some(&scheme), None, None, None, &mut size);
        if size == 0 {
            return None;
        }
        let mut buf = vec![0u8; size as usize];
        if PowerReadFriendlyName(
            None,
            Some(&scheme),
            None,
            None,
            Some(buf.as_mut_ptr()),
            &mut size,
        )
        .0 != 0
        {
            return None;
        }

        let wide: Vec<u16> = buf
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        let name = utf16_slice_to_string(&wide);
        if name.is_empty() {
            return None;
        }

        let mut fields = BTreeMap::new();
        fields.insert("name".into(), name);
        Some(ModuleData::new(
            "power_plan",
            "Power Plan",
            "{name}",
            fields,
        ))
    }
}

pub fn collect_bios() -> Option<ModuleData> {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let key = hklm
        .open_subkey("HARDWARE\\DESCRIPTION\\System\\BIOS")
        .ok()?;
    let vendor: String = key.get_value("BIOSVendor").unwrap_or_default();
    let version: String = key.get_value("BIOSVersion").unwrap_or_default();
    let date: String = key.get_value("BIOSReleaseDate").unwrap_or_default();

    let secure_boot = hklm
        .open_subkey("SYSTEM\\CurrentControlSet\\Control\\SecureBoot\\State")
        .ok()
        .and_then(|k| k.get_value::<u32, _>("UEFISecureBootEnabled").ok())
        .map(|v| {
            if v == 1 {
                "Secure Boot On"
            } else {
                "Secure Boot Off"
            }
        })
        .unwrap_or("");

    let tpm = hklm
        .open_subkey("SYSTEM\\CurrentControlSet\\Services\\TPM")
        .map(|_| "TPM")
        .unwrap_or("");

    if vendor.trim().is_empty() && version.trim().is_empty() {
        return None;
    }

    let mut fields = BTreeMap::new();
    fields.insert("vendor".into(), vendor.trim().to_string());
    fields.insert("version".into(), version.trim().to_string());
    fields.insert("date".into(), date.trim().to_string());
    fields.insert("secure_boot".into(), secure_boot.to_string());
    fields.insert("tpm".into(), tpm.to_string());

    Some(ModuleData::new(
        "bios",
        "Firmware",
        "{vendor}{?version} {version}{/}{?secure_boot} ({secure_boot}{?tpm}, {tpm}{/}){/}",
        fields,
    ))
}
